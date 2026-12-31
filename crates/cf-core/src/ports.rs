use crate::error::{CfError, Result};

/// Ports that are always taken on dev/ops machines — never auto-assigned.
pub const RESERVED_PORTS: &[u16] = &[
    80, 443, 1080, 1433, 1521, 2181, 2375, 2376, 3000, 3001, 3030, 3128, 3306, 3389, 4000, 4200, 4505,
    4506, 5000, 5001, 5432, 5555, 5672, 5900, 5984, 6379, 6443, 7000, 7001, 7199, 7474, 8000, 8001,
    8008, 8009, 8010, 8080, 8081, 8088, 8090, 8161, 8280, 8443, 8500, 8567, 8686, 8761, 8888, 8983,
    9000, 9001, 9042, 9090, 9091, 9092, 9200, 9300, 9418, 10000, 11211, 15672, 16379, 18080, 27017,
    28017, 50000, 50051,
];

pub fn is_reserved(port: u16) -> bool {
    RESERVED_PORTS.contains(&port)
}

pub fn port_is_free(port: u16) -> bool {
    port_is_free_on("127.0.0.1", port)
}

pub fn port_is_free_on(host: &str, port: u16) -> bool {
    std::net::TcpListener::bind((host, port)).is_ok()
}

/// Picks a free, non-reserved TCP port.
///   1. `preferred` if it is allowed and free
///   2. scan preferred+1..preferred+500 inside the 18000..=31999 custom range
///   3. scan 18000..=31999 skipping reserved
///   4. OS-assigned ephemeral port
pub fn pick_free_port(preferred: u16) -> Result<u16> {
    pick_free_port_on("127.0.0.1", preferred)
}

pub fn pick_free_port_on(host: &str, preferred: u16) -> Result<u16> {
    if preferred != 0 && !is_reserved(preferred) && port_is_free_on(host, preferred) {
        return Ok(preferred);
    }
    let mut candidate = if preferred >= 18000 && preferred <= 31999 { preferred } else { 18000 };
    for _ in 0..500 {
        candidate = if candidate >= 31999 { 18000 } else { candidate + 1 };
        if !is_reserved(candidate) && port_is_free_on(host, candidate) {
            return Ok(candidate);
        }
    }
    for p in 18000u16..=31999 {
        if !is_reserved(p) && port_is_free_on(host, p) {
            return Ok(p);
        }
    }
    let l = std::net::TcpListener::bind((host, 0))
        .map_err(|e| CfError::Server(format!("no free port on {host}: {e}")))?;
    let p = l.local_addr().map_err(|e| CfError::Server(e.to_string()))?.port();
    Ok(p)
}
