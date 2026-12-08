#![forbid(unsafe_code)]
use application_apis::*;
use std::path::Path;

fn main() {
    let ifaces = scan_interfaces(Path::new("/usr/share/dbus-1/interfaces"));
    let svcs = scan_services(Path::new("/usr/share/dbus-1/services"));
    let (ni, nm, ns) = summarize(&ifaces, &svcs);
    println!("dbus interfaces: {ni} ({nm} methods+signals)");
    println!("dbus services: {ns}");
    let passive = passive(&ifaces);
    println!("passive (no methods): {}", passive.len());
    for i in ifaces.iter().take(12) {
        println!(
            "  {} m={} s={} p={}",
            i.name,
            i.methods.len(),
            i.signals.len(),
            i.properties.len()
        );
    }
    for s in svcs.iter().take(8) {
        println!("  svc {} -> {}", s.name, s.exec);
    }
}
