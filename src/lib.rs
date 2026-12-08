#![forbid(unsafe_code)]
//! SigmaOS-application-apis — freedesktop D-Bus API inventory.
//!
//! Parses D-Bus introspection XML (/usr/share/dbus-1/interfaces),
//! .service activation files, and reports interface/method/
//! signal coverage.

use std::path::Path;

/// An introspected D-Bus interface.
#[derive(Debug, Clone, PartialEq)]
pub struct DBusInterface {
    pub name: String, // org.freedesktop.X
    pub node: String, // /org/freedesktop/X
    pub methods: Vec<String>,
    pub signals: Vec<String>,
    pub properties: Vec<String>,
}

/// Extract names from <tag name="X">...</tag> or self-closing <tag name="X"/>.
fn tag_text<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i..];
        let Some(gt_rel) = after.find('>') else { break };
        let gt = i + gt_rel;
        let tag_inner = &rest[i..gt];
        if tag_inner.trim_end().ends_with('/') {
            // self-closing: <method name="Do"/>
            if let Some(n) = first_attr(tag_inner) {
                out.push(n);
            }
            rest = &rest[gt + 1..];
            continue;
        }
        // paired tag — name attr is on the open tag
        if let Some(n) = first_attr(tag_inner) {
            out.push(n);
        }
        let inner_start = gt + 1;
        let Some(end_rel) = rest[inner_start..].find(&close) else {
            break;
        };
        rest = &rest[inner_start + end_rel + close.len()..];
    }
    out
}

/// Pull the first `name="..."` attribute value out of a tag fragment.
fn first_attr(tag: &str) -> Option<&str> {
    let marker = "name=\"";
    let i = tag.find(marker)? + marker.len();
    let j = tag[i..].find('"')? + i;
    Some(tag[i..j].trim())
}

/// Parse an introspection XML doc.
pub fn parse_introspection(xml: &str) -> Option<DBusInterface> {
    // interface name from <interface name="...">
    let name = {
        let marker = "<interface name=\"";
        let i = xml.find(marker)? + marker.len();
        let j = xml[i..].find('"')? + i;
        xml[i..j].to_string()
    };
    let node = {
        let marker = "<node name=\"";
        xml.find(marker)
            .and_then(|i| {
                let s = i + marker.len();
                xml[s..].find('"').map(|e| xml[s..s + e].to_string())
            })
            .unwrap_or_else(|| format!("/{name}"))
    };
    let methods = tag_text(xml, "method")
        .into_iter()
        .map(str::to_string)
        .collect();
    let signals = tag_text(xml, "signal")
        .into_iter()
        .map(str::to_string)
        .collect();
    let properties = tag_text(xml, "property")
        .into_iter()
        .map(str::to_string)
        .collect();
    Some(DBusInterface {
        name,
        node,
        methods,
        signals,
        properties,
    })
}

/// Scan an interfaces dir for .xml files.
pub fn scan_interfaces(dir: &Path) -> Vec<DBusInterface> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x == "xml").unwrap_or(false) {
            if let Ok(t) = std::fs::read_to_string(&p) {
                if let Some(mut i) = parse_introspection(&t) {
                    i.name = e
                        .file_name()
                        .to_string_lossy()
                        .trim_end_matches(".xml")
                        .to_string();
                    out.push(i);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// A D-Bus service activation entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Service {
    pub name: String,
    pub exec: String,
    pub systemd_unit: Option<String>,
}

/// Parse a .service file ([D-BUS Service] Name=/Exec=/SystemdService=).
pub fn parse_service(text: &str) -> Option<Service> {
    let mut name = None;
    let mut exec = None;
    let mut unit = None;
    for l in text.lines() {
        let l = l.trim();
        if let Some(v) = l.strip_prefix("Name=") {
            name = Some(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix("Exec=") {
            exec = Some(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix("SystemdService=") {
            unit = Some(v.trim().to_string());
        }
    }
    Some(Service {
        name: name?,
        exec: exec.unwrap_or_default(),
        systemd_unit: unit,
    })
}

/// Scan a services dir for .service files.
pub fn scan_services(dir: &Path) -> Vec<Service> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x == "service").unwrap_or(false) {
            if let Ok(t) = std::fs::read_to_string(&p) {
                if let Some(s) = parse_service(&t) {
                    out.push(s);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Coverage summary.
pub fn summarize(ifaces: &[DBusInterface], svcs: &[Service]) -> (usize, usize, usize) {
    let methods: usize = ifaces.iter().map(|i| i.methods.len()).sum();
    let signals: usize = ifaces.iter().map(|i| i.signals.len()).sum();
    (ifaces.len(), methods + signals, svcs.len())
}

/// Interfaces with no methods (signal/property-only).
pub fn passive(ifaces: &[DBusInterface]) -> Vec<&DBusInterface> {
    ifaces.iter().filter(|i| i.methods.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parse_iface() {
        let x = "<node name=\"/org/freedesktop/Example\">\n<interface name=\"org.freedesktop.Example\">\n<method name=\"Do\"/>\n<signal name=\"Changed\"/>\n<property name=\"State\" type=\"s\" access=\"read\"/>\n</interface>\n</node>";
        let i = parse_introspection(x).unwrap();
        assert_eq!(i.name, "org.freedesktop.Example");
        assert_eq!(i.methods, vec!["Do"]);
        assert_eq!(i.signals, vec!["Changed"]);
        assert_eq!(i.properties, vec!["State"]);
    }

    #[test]
    fn parse_svc() {
        let s = parse_service(
            "[D-BUS Service]\nName=org.foo.Bar\nExec=/usr/bin/bar\nSystemdService=bar.service\n",
        )
        .unwrap();
        assert_eq!(s.name, "org.foo.Bar");
        assert_eq!(s.systemd_unit.as_deref(), Some("bar.service"));
    }

    #[test]
    fn scan_fixture() {
        let d = std::env::temp_dir().join(format!("dbus-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("org.test.Iface.xml"),
            "<interface name=\"x\"><method name=\"M\"/></interface>",
        )
        .unwrap();
        let v = scan_interfaces(&d);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].methods, vec!["M"]);
        let _ = fs::remove_dir_all(&d);
    }
}
