use std::collections::HashMap;
use std::ffi::CStr;
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

use crate::model::{NetworkInterface, NetworkReport};
use crate::sysfs::{read_i64, read_trimmed, read_u32, sorted_dir_entries};

type IpMap = HashMap<String, (Vec<String>, Vec<String>)>;

fn parse_proc_net_dev(content: &str) -> HashMap<String, (u64, u64)> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        let cols: Vec<&str> = rest.split_whitespace().collect();
        if cols.len() >= 9 {
            let rx = cols[0].parse::<u64>().unwrap_or(0);
            let tx = cols[8].parse::<u64>().unwrap_or(0);
            map.insert(iface.trim().to_string(), (rx, tx));
        }
    }
    map
}

/// Parse `/proc/net/route` to find `(default_gateway_ipv4, default_interface)` without `ip route`.
pub fn parse_default_route(content: &str) -> (Option<String>, Option<String>) {
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 8 {
            continue;
        }
        let iface = cols[0];
        let dest = cols[1];
        let gw_hex = cols[2];
        let flags = u32::from_str_radix(cols[3], 16).unwrap_or(0);
        let mask = cols[7];

        // Default route: Destination 00000000, Mask 00000000, RTF_UP (0x1) & RTF_GATEWAY (0x2)
        if dest == "00000000" && mask == "00000000" && (flags & 0x2) != 0 {
            if let Ok(raw) = u32::from_str_radix(gw_hex, 16) {
                if raw != 0 {
                    let ip = Ipv4Addr::from(raw.to_ne_bytes());
                    return (Some(ip.to_string()), Some(iface.to_string()));
                }
            }
        }
    }
    (None, None)
}

fn collect_interface_ips() -> IpMap {
    let mut map: IpMap = HashMap::new();
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 || ifap.is_null() {
            return map;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() {
                let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                let family = (*ifa.ifa_addr).sa_family as i32;
                if family == libc::AF_INET {
                    let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let ip = Ipv4Addr::from(sa.sin_addr.s_addr.to_ne_bytes());
                    if !ip.is_loopback() {
                        let entry = map.entry(name).or_default();
                        let s = ip.to_string();
                        if !entry.0.contains(&s) {
                            entry.0.push(s);
                        }
                    }
                } else if family == libc::AF_INET6 {
                    let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                    let ip = Ipv6Addr::from(sa.sin6_addr.s6_addr);
                    let is_link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
                    if !ip.is_loopback() && !is_link_local {
                        let entry = map.entry(name).or_default();
                        let s = ip.to_string();
                        if !entry.1.contains(&s) {
                            entry.1.push(s);
                        }
                    }
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
    }
    map
}

fn parse_resolv_conf(etc_root: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(etc_root.join("resolv.conf")) else {
        return Vec::new();
    };
    let mut servers = Vec::new();
    for line in content.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if let Some(rest) = trimmed.strip_prefix("nameserver") {
            if let Some(ip) = rest.split_whitespace().next() {
                let s = ip.to_string();
                if !servers.contains(&s) {
                    servers.push(s);
                }
            }
        }
    }
    servers
}

fn detect_iface_kind(dir: &Path, if_type: Option<&str>) -> Option<String> {
    if dir.join("wireless").is_dir() || dir.join("phy80211").exists() {
        Some("wifi".into())
    } else if dir.join("bridge").is_dir() {
        Some("bridge".into())
    } else if dir.join("tun_flags").exists() {
        Some("tun".into())
    } else if if_type == Some("1") && dir.join("device").exists() {
        Some("ethernet".into())
    } else if if_type == Some("1") {
        Some("virtual".into())
    } else {
        None
    }
}

/// Collect network interfaces, traffic, IPs, DNS servers, and default gateway from custom roots.
pub fn collect_with_context(
    sys_root: &Path,
    proc_root: &Path,
    etc_root: &Path,
    ip_map: &IpMap,
) -> Result<NetworkReport, String> {
    let traffic = fs::read_to_string(proc_root.join("net/dev"))
        .map(|c| parse_proc_net_dev(&c))
        .unwrap_or_default();

    let (default_gateway, default_interface) = fs::read_to_string(proc_root.join("net/route"))
        .map(|c| parse_default_route(&c))
        .unwrap_or((None, None));

    let net_dir = sys_root.join("class/net");
    let iface_dirs = sorted_dir_entries(&net_dir, |name, path| path.is_dir() && name != "lo");

    let mut interfaces = Vec::with_capacity(iface_dirs.len());
    for dir in iface_dirs {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        let if_type = read_trimmed(&dir.join("type"));
        let kind = detect_iface_kind(&dir, if_type.as_deref());
        let mtu = read_u32(&dir.join("mtu"));
        let speed_mbps = read_i64(&dir.join("speed"))
            .filter(|&v| v >= 0)
            .map(|v| v as u32);
        let (rx_bytes, tx_bytes) = traffic.get(&name).copied().unwrap_or((0, 0));
        let (ipv4_addrs, ipv6_addrs) = ip_map.get(&name).cloned().unwrap_or_default();

        interfaces.push(NetworkInterface {
            name,
            if_type,
            kind,
            mtu,
            mac_address: read_trimmed(&dir.join("address")),
            operstate: read_trimmed(&dir.join("operstate")).unwrap_or_else(|| "unknown".into()),
            speed_mbps,
            duplex: read_trimmed(&dir.join("duplex")),
            ipv4_addrs,
            ipv6_addrs,
            rx_bytes,
            tx_bytes,
        });
    }

    Ok(NetworkReport {
        interfaces,
        default_gateway,
        default_interface,
        dns_servers: parse_resolv_conf(etc_root),
    })
}

/// Collect network interfaces, byte counters, and default gateway from `sys_root` and `proc_root`.
pub fn collect_from(sys_root: &Path, proc_root: &Path) -> Result<NetworkReport, String> {
    collect_with_context(
        sys_root,
        proc_root,
        Path::new("/nonexistent"),
        &IpMap::new(),
    )
}

/// Collect network telemetry from `/sys`, `/proc`, `/etc`, and `getifaddrs`.
pub fn collect() -> Result<NetworkReport, String> {
    let ip_map = collect_interface_ips();
    collect_with_context(
        Path::new("/sys"),
        Path::new("/proc"),
        Path::new("/etc"),
        &ip_map,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_parse_default_route() {
        let route = "\
Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT
eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0
eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0
";
        let (gw, iface) = parse_default_route(route);
        assert_eq!(iface.as_deref(), Some("eth0"));
        #[cfg(target_endian = "little")]
        assert_eq!(gw.as_deref(), Some("192.168.1.1"));
    }

    #[test]
    fn test_collect_network_from_synthetic_roots() {
        let root = TestRoot::new("network");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");
        let etc_root = root.mkdir("etc");

        root.mkdir("sys/class/net/lo");
        root.mkdir("sys/class/net/enp3s0/device");
        root.write("sys/class/net/enp3s0/type", "1\n");
        root.write("sys/class/net/enp3s0/mtu", "1500\n");
        root.write("sys/class/net/enp3s0/address", "aa:bb:cc:dd:ee:ff\n");
        root.write("sys/class/net/enp3s0/operstate", "up\n");
        root.write("sys/class/net/enp3s0/speed", "1000\n");
        root.write("sys/class/net/enp3s0/duplex", "full\n");
        root.write(
            "etc/resolv.conf",
            "# comment\nnameserver 1.1.1.1\nnameserver 9.9.9.9\n",
        );

        root.write(
            "proc/net/dev",
            "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo:    1000       10    0    0    0     0          0         0     1000       10    0    0    0     0       0          0
enp3s0: 1234567     1000    0    0    0     0          0         0   765432      500    0    0    0     0       0          0
",
        );
        root.write(
            "proc/net/route",
            "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\nenp3s0\t00000000\t0100000A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n",
        );

        let mut ip_map = IpMap::new();
        ip_map.insert(
            "enp3s0".into(),
            (vec!["10.0.0.42".into()], vec!["fd00::42".into()]),
        );

        let net = collect_with_context(&sys_root, &proc_root, &etc_root, &ip_map)
            .expect("network collect succeeds");
        assert_eq!(net.interfaces.len(), 1);
        assert_eq!(net.interfaces[0].name, "enp3s0");
        assert_eq!(net.interfaces[0].kind.as_deref(), Some("ethernet"));
        assert_eq!(net.interfaces[0].mtu, Some(1500));
        assert_eq!(net.interfaces[0].ipv4_addrs, vec!["10.0.0.42"]);
        assert_eq!(net.interfaces[0].ipv6_addrs, vec!["fd00::42"]);
        assert_eq!(net.interfaces[0].speed_mbps, Some(1000));
        assert_eq!(net.interfaces[0].rx_bytes, 1_234_567);
        assert_eq!(net.interfaces[0].tx_bytes, 765_432);
        assert_eq!(net.dns_servers, vec!["1.1.1.1", "9.9.9.9"]);
        assert_eq!(net.default_interface.as_deref(), Some("enp3s0"));
        #[cfg(target_endian = "little")]
        assert_eq!(net.default_gateway.as_deref(), Some("10.0.0.1"));
    }
}
