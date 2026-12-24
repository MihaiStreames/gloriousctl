use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::net::ToSocketAddrs;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::ensure;
use native_tls::TlsConnector;
use serde::Deserialize;

use crate::devices::Out;
use crate::hid::Transport;

const HOST: &str = "gloriouscore.nyc3.digitaloceanspaces.com";
const VERSIONS: &str = "/CORE2/versions-manifest.prod.json";

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_RESPONSE: u64 = 1 << 20;

#[derive(Deserialize)]
struct Versions {
    #[serde(rename = "Mouse")]
    mice: Vec<Release>,
}

#[derive(Deserialize)]
struct Release {
    #[serde(rename = "productId")]
    core_id: String,
    version_device: String,
    version_receiver: String,
    #[serde(rename = "downloadPath")]
    url: String,
}

impl Release {
    fn find(json: &str, core_id: &str) -> Result<Self> {
        let versions: Versions = serde_json::from_str(json).context("reading the firmware list")?;
        versions
            .mice
            .into_iter()
            .find(|release| release.core_id == core_id)
            .with_context(|| format!("{core_id} is not in the firmware list"))
    }

    fn version(&self, transport: Transport) -> &str {
        match transport {
            Transport::USB => &self.version_device,
            Transport::Dongle => &self.version_receiver,
        }
    }
}

// TODO: find a way to stabilize this so that it can flash as well
pub fn check(out: &Out, installed: Option<&str>) -> Result<()> {
    // dry run
    let Some(installed) = installed else {
        println!("{:>11}: GET https://{HOST}{VERSIONS}", "latest");
        return Ok(());
    };

    let release = Release::find(body(&fetch(HOST, VERSIONS)?)?, &out.model.core_id())?;

    let latest = release.version(out.transport);
    let part = out.transport.endpoint();
    println!("{} {part}: latest firmware is {latest}", out.model.name());

    if is_newer(latest, installed)? {
        println!(
            "installed is {installed}, get the update (a Windows program) from:\n{}",
            release.url
        );
    } else {
        println!("installed is {installed}, nothing to update");
    }

    Ok(())
}

// one GET isn't worth an http crate
fn fetch(host: &str, path: &str) -> Result<String> {
    let tcp = connect(host).with_context(|| format!("connecting to {host}"))?;
    tcp.set_read_timeout(Some(TIMEOUT))?;
    tcp.set_write_timeout(Some(TIMEOUT))?;

    let mut tls = TlsConnector::new()?
        .connect(host, tcp)
        .map_err(|e| anyhow!("securing the connection to {host}: {e}"))?;

    // http/1.0 so the answer isn't chunked
    write!(tls, "GET {path} HTTP/1.0\r\nHost: {host}\r\n\r\n")?;

    let mut response = String::new();
    tls.take(MAX_RESPONSE)
        .read_to_string(&mut response)
        .with_context(|| format!("reading from {host}"))?;

    Ok(response)
}

// connect_timeout only takes one address at a time
fn connect(host: &str) -> Result<TcpStream> {
    let mut result = Err(anyhow!("it has no address"));

    for address in (host, 443).to_socket_addrs()? {
        result = TcpStream::connect_timeout(&address, TIMEOUT).map_err(Into::into);
        if result.is_ok() {
            break;
        }
    }

    result
}

fn body(response: &str) -> Result<&str> {
    let (head, body) = response
        .split_once("\r\n\r\n")
        .context("the server did not answer in http")?;

    let status = head.lines().next().unwrap_or_default();
    ensure!(
        status.split(' ').nth(1) == Some("200"),
        "the server answered '{status}'"
    );

    Ok(body)
}

fn is_newer(latest: &str, installed: &str) -> Result<bool> {
    Ok(parts(latest)? > parts(installed)?)
}

// glorious mixes 01.00 with 1.0.0.0 and 265 with 0265
fn parts(version: &str) -> Result<Vec<u32>> {
    let mut parts = version
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u32>, _>>()
        .with_context(|| format!("unreadable firmware version '{version}'"))?;

    while parts.last() == Some(&0) {
        parts.pop();
    }

    Ok(parts)
}

#[cfg(test)]
#[path = "../tests/firmware.rs"]
mod tests;
