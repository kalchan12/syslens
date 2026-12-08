use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

use crate::model::{ListeningPort, PortExposure, PortProtocol};

fn decode_ipv4(hex: &str) -> Option<IpAddr> {
    if hex.len() != 8 {
        return None;
    }
    let raw = u32::from_str_radix(hex, 16).ok()?;
    Some(IpAddr::V4(Ipv4Addr::from(raw.to_ne_bytes())))
}

fn decode_ipv6(hex: &str) -> Option<IpAddr> {
    if hex.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    let (chunks, _) = bytes.as_chunks_mut::<4>();
    for (i, chunk) in chunks.iter_mut().enumerate() {
        let word = u32::from_str_radix(&hex[i * 8..(i + 1) * 8], 16).ok()?;
        chunk.copy_from_slice(&word.to_ne_bytes());
    }
    Some(IpAddr::V6(Ipv6Addr::from(bytes)))
}

fn classify_exposure(ip: IpAddr) -> PortExposure {
    if ip.is_loopback() {
        PortExposure::Loopback
    } else if ip.is_unspecified() {
        PortExposure::Wildcard
    } else {
        match ip {
            IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
                Some(v4) if v4.is_loopback() => PortExposure::Loopback,
                Some(v4) if v4.is_unspecified() => PortExposure::Wildcard,
                _ => PortExposure::Address,
            },
            IpAddr::V4(_) => PortExposure::Address,
        }
    }
}

/// Parse `/proc/net/{tcp,tcp6,udp,udp6}` table contents into listening [`ListeningPort`] entries.
pub fn parse_proc_net_sockets(content: &str, protocol: PortProtocol) -> Vec<ListeningPort> {
    let is_tcp = matches!(protocol, PortProtocol::Tcp | PortProtocol::Tcp6);
    let is_v6 = matches!(protocol, PortProtocol::Tcp6 | PortProtocol::Udp6);

    let mut ports = Vec::new();
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }
        let state = cols[3];
        // 0A = TCP_LISTEN; 07 = UDP bound/unconnected socket
        let is_listening = if is_tcp {
            state.eq_ignore_ascii_case("0A")
        } else {
            state.eq_ignore_ascii_case("07")
        };
        if !is_listening {
            continue;
        }

        let Some((ip_hex, port_hex)) = cols[1].split_once(':') else {
            continue;
        };
        let Ok(port) = u16::from_str_radix(port_hex, 16) else {
            continue;
        };
        if port == 0 {
            continue;
        }

        let ip = if is_v6 {
            decode_ipv6(ip_hex)
        } else {
            decode_ipv4(ip_hex)
        };
        let Some(ip) = ip else {
            continue;
        };

        let uid = cols[7].parse::<u32>().unwrap_or(0);
        let inode = cols[9].parse::<u64>().unwrap_or(0);

        ports.push(ListeningPort {
            protocol,
            local_addr: ip.to_string(),
            port,
            exposure: classify_exposure(ip),
            uid,
            inode,
        });
    }

    ports
}

/// Collect listening TCP/UDP sockets natively from `<proc_root>/net/*`.
pub fn collect_from(proc_root: &Path) -> Result<Vec<ListeningPort>, String> {
    let sources = [
        ("net/tcp", PortProtocol::Tcp),
        ("net/tcp6", PortProtocol::Tcp6),
        ("net/udp", PortProtocol::Udp),
        ("net/udp6", PortProtocol::Udp6),
    ];

    let mut all = Vec::new();
    for (rel, proto) in sources {
        if let Ok(content) = fs::read_to_string(proc_root.join(rel)) {
            all.extend(parse_proc_net_sockets(&content, proto));
        }
    }

    all.sort_by(|a, b| {
        a.port
            .cmp(&b.port)
            .then_with(|| a.protocol.cmp(&b.protocol))
            .then_with(|| a.local_addr.cmp(&b.local_addr))
    });
    all.dedup_by(|a, b| {
        a.protocol == b.protocol && a.local_addr == b.local_addr && a.port == b.port
    });

    Ok(all)
}

/// Collect listening TCP/UDP sockets from `/proc/net/*`.
pub fn collect() -> Result<Vec<ListeningPort>, String> {
    collect_from(Path::new("/proc"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_ports_from_synthetic_proc_net() {
        let root = TestRoot::new("ports");
        root.write(
            "net/tcp",
            "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:0277 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 1001 1 0 1 0
   1: 00000000:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 1002 1 0 1 0
   2: 0100007F:1F90 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 1003 1 0 1 0
",
        );
        root.write(
            "net/tcp6",
            "\
  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000000000000000000001000000:14E9 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 2001 1 0 1 0
",
        );
        root.write(
            "net/udp",
            "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000:0044 00000000:0000 07 00000000:00000000 00:00000000 00000000     0        0 3001 2
",
        );

        let ports = collect_from(root.path()).expect("ports collection succeeds");
        assert_eq!(ports.len(), 4);

        // Sorted by port ascending: 22 (SSH), 68 (UDP), 631 (IPP), 5353 (TCP6)
        assert_eq!(ports[0].port, 22);
        assert_eq!(ports[0].protocol, PortProtocol::Tcp);
        assert_eq!(ports[0].exposure, PortExposure::Wildcard);

        assert_eq!(ports[1].port, 68);
        assert_eq!(ports[1].protocol, PortProtocol::Udp);
        assert_eq!(ports[1].exposure, PortExposure::Wildcard);

        assert_eq!(ports[2].port, 631);
        assert_eq!(ports[2].exposure, PortExposure::Loopback);

        assert_eq!(ports[3].port, 5353);
        assert_eq!(ports[3].protocol, PortProtocol::Tcp6);
        #[cfg(target_endian = "little")]
        assert_eq!(ports[3].exposure, PortExposure::Loopback);
    }
}
