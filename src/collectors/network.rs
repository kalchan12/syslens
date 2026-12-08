use std::collections::HashMap;
use std::fs;
use std::net::Ipv4Addr;
use std::path::Path;

use crate::model::{NetworkInterface, NetworkReport};
use crate::sysfs::{read_i64, read_trimmed, sorted_dir_entries};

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

/// Collect network interfaces, byte counters, and default gateway from `sys_root` and `proc_root`.
pub fn collect_from(sys_root: &Path, proc_root: &Path) -> Result<NetworkReport, String> {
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

        let speed_mbps = read_i64(&dir.join("speed"))
            .filter(|&v| v >= 0)
            .map(|v| v as u32);
        let (rx_bytes, tx_bytes) = traffic.get(&name).copied().unwrap_or((0, 0));

        interfaces.push(NetworkInterface {
            name,
            if_type: read_trimmed(&dir.join("type")),
            mac_address: read_trimmed(&dir.join("address")),
            operstate: read_trimmed(&dir.join("operstate")).unwrap_or_else(|| "unknown".into()),
            speed_mbps,
            duplex: read_trimmed(&dir.join("duplex")),
            rx_bytes,
            tx_bytes,
        });
    }

    Ok(NetworkReport {
        interfaces,
        default_gateway,
        default_interface,
    })
}

/// Collect network telemetry from `/sys` and `/proc`.
pub fn collect() -> Result<NetworkReport, String> {
    collect_from(Path::new("/sys"), Path::new("/proc"))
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

        root.mkdir("sys/class/net/lo");
        root.write("sys/class/net/enp3s0/type", "1\n");
        root.write("sys/class/net/enp3s0/address", "aa:bb:cc:dd:ee:ff\n");
        root.write("sys/class/net/enp3s0/operstate", "up\n");
        root.write("sys/class/net/enp3s0/speed", "1000\n");
        root.write("sys/class/net/enp3s0/duplex", "full\n");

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

        let net = collect_from(&sys_root, &proc_root).expect("network collect succeeds");
        assert_eq!(net.interfaces.len(), 1);
        assert_eq!(net.interfaces[0].name, "enp3s0");
        assert_eq!(net.interfaces[0].speed_mbps, Some(1000));
        assert_eq!(net.interfaces[0].rx_bytes, 1_234_567);
        assert_eq!(net.interfaces[0].tx_bytes, 765_432);
        assert_eq!(net.default_interface.as_deref(), Some("enp3s0"));
        #[cfg(target_endian = "little")]
        assert_eq!(net.default_gateway.as_deref(), Some("10.0.0.1"));
    }
}
