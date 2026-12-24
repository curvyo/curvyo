//! The console lines of the cloud link's states (`specs/yccg-cloud` ux-notes 22.12; criteria 76,
//! 84, 87): one line per change a maker reads in the service journal, none per retry.

use std::time::Duration;

/// "2 min 14 s", "45 s", "1 h 3 min".
#[must_use]
pub fn span(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0..=59 => format!("{s} s"),
        60..=3599 => format!("{} min {} s", s / 60, s % 60),
        _ => format!("{} h {} min", s / 3600, (s % 3600) / 60),
    }
}

/// The line for the change from `before` to `word` on the cloud at `host`; `lost_for` is how
/// long the link was down when it comes back. `None` when the change is not worth a line (a
/// retry while the link is down).
#[must_use]
pub fn line(before: &str, word: &str, host: &str, lost_for: Option<Duration>) -> Option<String> {
    Some(match word {
        "linked" => match lost_for {
            Some(d) => format!("Cloud: online again after {}", span(d)),
            None => "Cloud: online".to_owned(),
        },
        "connecting" if before == "linked" => "Cloud: link lost; trying again".to_owned(),
        "connecting" => return None,
        "owner-disabled" => {
            format!("Cloud: owner disabled on {host}; the local network still works")
        }
        "deleted" => format!("Cloud: room deleted on {host}; local network only"),
        "removed" => format!("Cloud: removed from its room on {host}; local network only"),
        "cloud-too-old" => {
            format!("Cloud: {host} must be updated for machines; local network only")
        }
        "certificate" => format!("Cloud: the certificate of {host} is not trusted; trying again"),
        "login-required" => {
            format!("Cloud: {host} asks for a login; an owner's Curvyo app links the room")
        }
        "rotation-pending" => "Cloud: the new cloud key waits for an owner's Curvyo app".to_owned(),
        other => format!("Cloud: {other} ({host})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_has_its_22_12_line_and_a_retry_has_none() {
        let host = "cloud.example.org";
        assert_eq!(line("", "linked", host, None).unwrap(), "Cloud: online");
        assert_eq!(
            line("linked", "connecting", host, None).unwrap(),
            "Cloud: link lost; trying again"
        );
        assert_eq!(line("connecting", "connecting", host, None), None);
        assert_eq!(line("", "connecting", host, None), None);
        assert_eq!(
            line("connecting", "linked", host, Some(Duration::from_secs(134))).unwrap(),
            "Cloud: online again after 2 min 14 s"
        );
        assert_eq!(
            line("linked", "owner-disabled", host, None).unwrap(),
            "Cloud: owner disabled on cloud.example.org; the local network still works"
        );
        assert_eq!(
            line("linked", "deleted", host, None).unwrap(),
            "Cloud: room deleted on cloud.example.org; local network only"
        );
        assert_eq!(
            line("", "cloud-too-old", host, None).unwrap(),
            "Cloud: cloud.example.org must be updated for machines; local network only"
        );
        assert_eq!(span(Duration::from_secs(45)), "45 s");
        assert_eq!(span(Duration::from_secs(3780)), "1 h 3 min");
    }
}
