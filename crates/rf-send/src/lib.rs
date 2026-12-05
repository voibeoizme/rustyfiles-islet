//! Send files, one feature over two protocols. rustyfiles on another computer (Windows or macOS) takes files the rustyfiles way
//! (`rf-nearby`: QUIC, pairing, trusted devices); Islet on a PC or a phone takes them the Islet way (`rf-isletlan`). The user sees
//! neither: one list of devices, each shown once (a computer with both is reached the rustyfiles way, the faster and the one that
//! knows trusted devices), and a phone without either through a QR code in the browser.
//!
//! Pure: the apps feed the devices each protocol sees and get back what to show and which way to send to each.

/// Which way a device takes files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Via {
    /// rustyfiles' own protocol, by the device's id there.
    Rustyfiles(String),
    /// Islet's protocol, by the device's id there.
    Islet(String),
}

/// A device in the one list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub phone: bool,
    /// Paired: what it sends is taken without a question.
    pub trusted: bool,
    pub via: Via,
}

/// A device rustyfiles' protocol sees: its id, name, system ("windows", "macos", ...) and whether it is trusted.
pub struct RustyfilesPeer<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub os: &'a str,
    pub trusted: bool,
}

/// A device Islet's protocol sees: its id, name and whether it is a phone.
pub struct IsletPeer<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub phone: bool,
}

/// A name as compared across the protocols: trimmed, case and spacing ignored (each app may write it a little differently).
pub fn same_name(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    norm(a) == norm(b)
}

/// The one list: the trusted devices first, then by name; a device seen both ways once, the rustyfiles way.
pub fn merge(rustyfiles: &[RustyfilesPeer], islet: &[IsletPeer]) -> Vec<Device> {
    let mut all: Vec<Device> = rustyfiles
        .iter()
        .map(|p| Device { name: p.name.to_string(), phone: matches!(p.os, "android" | "ios"), trusted: p.trusted, via: Via::Rustyfiles(p.id.to_string()) })
        .collect();
    for p in islet {
        if rustyfiles.iter().any(|r| same_name(r.name, p.name)) {
            continue;
        }
        all.push(Device { name: p.name.to_string(), phone: p.phone, trusted: false, via: Via::Islet(p.id.to_string()) });
    }
    all.sort_by(|a, b| b.trusted.cmp(&a.trusted).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_seen_both_ways_is_listed_once_the_rustyfiles_way() {
        let r = [RustyfilesPeer { id: "r1", name: "Desk PC", os: "windows", trusted: false }];
        let i = [IsletPeer { id: "i1", name: "desk  pc", phone: false }, IsletPeer { id: "i2", name: "Pixel", phone: true }];
        let all = merge(&r, &i);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].via, Via::Rustyfiles("r1".into()));
        assert_eq!(all[1], Device { name: "Pixel".into(), phone: true, trusted: false, via: Via::Islet("i2".into()) });
    }

    #[test]
    fn trusted_devices_come_first() {
        let r = [RustyfilesPeer { id: "a", name: "Zed", os: "macos", trusted: true }, RustyfilesPeer { id: "b", name: "Alpha", os: "windows", trusted: false }];
        let i = [IsletPeer { id: "c", name: "Beta", phone: true }];
        let names: Vec<_> = merge(&r, &i).into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["Zed", "Alpha", "Beta"]);
    }

    #[test]
    fn names_compare_loosely() {
        assert!(same_name(" My  Laptop ", "my laptop"));
        assert!(!same_name("Laptop", "Laptop 2"));
    }
}
