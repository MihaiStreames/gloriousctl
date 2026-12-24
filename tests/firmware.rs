use super::*;

// two entries of the real list
const LIST: &str = r#"{
  "Core": { "version": "2.1.25", "downloadPath": "https://example.com/core.zip", "macDownloadPath": "" },
  "Mouse": [
    {
      "name": "Model O",
      "productId": "ModelOWireless",
      "version_device": "0.3.8.1",
      "version_receiver": "0.3.8.1",
      "downloadPath": "https://example.com/o.zip"
    },
    {
      "name": "MODEL O 3 WIRELESS",
      "productId": "ModelO3Wireless",
      "version_device": "1.3.3",
      "version_receiver": "1.0.0",
      "version_dock": "1.1.0",
      "downloadPath": "https://example.com/o3.zip"
    }
  ]
}"#;

#[test]
fn a_release_is_found_by_its_core_id() {
    let release = Release::find(LIST, "ModelO3Wireless").unwrap();
    assert_eq!(release.version(Transport::USB), "1.3.3");
    assert_eq!(release.version(Transport::Dongle), "1.0.0");
    assert_eq!(release.url, "https://example.com/o3.zip");

    assert!(Release::find(LIST, "ModelO2Wireless").is_err());
    assert!(Release::find(&LIST[..LIST.len() / 2], "ModelOWireless").is_err());
}

#[test]
fn versions_compare_however_they_are_written() {
    for (latest, installed) in [("265", "0265"), ("01.00", "1.0.0.0"), ("01.00.08.00", "1.0.8.0")] {
        assert!(!is_newer(latest, installed).unwrap(), "{latest} {installed}");
        assert!(!is_newer(installed, latest).unwrap(), "{latest} {installed}");
    }

    for (latest, installed) in [
        ("266", "265"),
        ("0.3.8.7", "0.3.8.1"),
        ("1.0.10", "1.0.9.9"),
        ("2024", "265"),
    ] {
        assert!(is_newer(latest, installed).unwrap(), "{latest} {installed}");
        assert!(!is_newer(installed, latest).unwrap(), "{latest} {installed}");
    }
}

// reading it as 0 would say there is nothing to update
#[test]
fn an_unreadable_version_is_an_error() {
    for version in ["", "1.x", "26a", "1..2"] {
        assert!(is_newer(version, "265").is_err(), "{version}");
        assert!(is_newer("265", version).is_err(), "{version}");
    }
}

#[test]
fn only_a_successful_answer_has_a_body() {
    assert_eq!(body("HTTP/1.0 200 OK\r\nA: b\r\n\r\n{}\r\n\r\n").unwrap(), "{}\r\n\r\n");

    let err = body("HTTP/1.0 403 Forbidden\r\n\r\n<Error/>").unwrap_err().to_string();
    assert!(err.contains("403 Forbidden"), "{err}");
    assert!(body("").is_err());
}
