//! The upload settings: whether the website files go to a server by SFTP, where to, and the trusted host key
//! (ADR 0027), stored beside the display settings (ADR 0010). The password is not among them: it is in the keychain.

use oh3_upload::{HostKey, Target};

/// Storage key of the switch (`on`/`off`).
const ENABLED_KEY: &str = "website_upload";
/// Storage key of the server's name or address.
const HOST_KEY: &str = "website_upload_host";
/// Storage key of the port (1-65535).
const PORT_KEY: &str = "website_upload_port";
/// Storage key of the login.
const USER_KEY: &str = "website_upload_user";
/// Storage key of the remote folder; empty is the login folder.
const FOLDER_KEY: &str = "website_upload_folder";
/// Storage key of the trusted host key as `<algorithm> <base64>` ([`HostKey::to_line()`]); empty for none.
const HOST_KEY_KEY: &str = "website_upload_host_key";
/// Storage key of the `host:port` the trusted key belongs to.
const HOST_KEY_FOR_KEY: &str = "website_upload_host_key_for";

/// The SSH port, the default.
pub const DEFAULT_PORT: u16 = 22;

/// Where the website files are uploaded to, if at all. Kept apart from the `Copy` [`super::Settings`]: it holds text.
#[derive(Debug, Clone, PartialEq)]
pub struct UploadSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub user: String,
    /// The remote folder as the user wrote it: empty for the login folder, relative to it, or absolute.
    pub folder: String,
    /// The trusted host key and the `host` and `port` it was trusted for: a key is only valid for its server.
    trusted: Option<(HostKey, String, u16)>,
}

impl Default for UploadSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: DEFAULT_PORT,
            user: String::new(),
            folder: String::new(),
            trusted: None,
        }
    }
}

impl UploadSettings {
    /// Reads the stored values; missing storage, a missing key or a damaged value gives that value's default (off,
    /// port 22, empty, no key). A port outside 1-65535 is 22. A host key that does not parse, or that was trusted for
    /// another `host:port` than the stored one, is none.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let read = |key: &str| storage.and_then(|storage| storage.get_string(key)).unwrap_or_default();
        let host = read(HOST_KEY);
        let port = port_of(&read(PORT_KEY));
        let trusted = HostKey::parse(&read(HOST_KEY_KEY))
            .ok()
            .filter(|_| read(HOST_KEY_FOR_KEY) == server(&host, port))
            .map(|key| (key, host.clone(), port));
        Self {
            enabled: read(ENABLED_KEY) == "on",
            host,
            port,
            user: read(USER_KEY),
            folder: read(FOLDER_KEY),
            trusted,
        }
    }

    /// Writes the values, the host, user and folder trimmed, and the trusted key with the `host:port` it belongs to;
    /// a key trusted for another host or port than the ones saved is dropped. eframe flushes them to the file.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let target = self.target();
        storage.set_string(ENABLED_KEY, if self.enabled { "on" } else { "off" }.to_owned());
        storage.set_string(PORT_KEY, target.port.to_string());
        storage.set_string(HOST_KEY_KEY, self.trusted().map_or_else(String::new, HostKey::to_line));
        storage.set_string(HOST_KEY_FOR_KEY, server(&target.host, target.port));
        storage.set_string(HOST_KEY, target.host);
        storage.set_string(USER_KEY, target.user);
        storage.set_string(FOLDER_KEY, target.folder);
    }

    /// The trusted host key, if it belongs to the current host and port.
    pub fn trusted(&self) -> Option<&HostKey> {
        let (key, host, port) = self.trusted.as_ref()?;
        (host.trim() == self.host.trim() && *port == self.port).then_some(key)
    }

    /// Forgets a trusted key that belongs to another host or port than the current ones, so that setting them back
    /// later does not bring it back (ADR 0027: changing the host or the port forgets the key).
    pub fn forget_foreign_key(&mut self) {
        if self.trusted().is_none() {
            self.trusted = None;
        }
    }

    /// Trusts `key` for the current host and port.
    pub fn trust(&mut self, key: HostKey) {
        self.trusted = Some((key, self.host.clone(), self.port));
    }

    /// The server, login and folder, trimmed.
    pub fn target(&self) -> Target {
        Target {
            host: self.host.trim().to_owned(),
            port: self.port,
            user: self.user.trim().to_owned(),
            folder: self.folder.trim().to_owned(),
        }
    }

    /// Whether the upload can run: host and user are not empty, the port is 1-65535.
    pub fn is_complete(&self) -> bool {
        !self.host.trim().is_empty() && !self.user.trim().is_empty() && self.port != 0
    }
}

/// The stored port, or 22 when it is no number in 1-65535.
fn port_of(text: &str) -> u16 {
    text.parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .unwrap_or(DEFAULT_PORT)
}

/// The `host:port` a trusted key is stored for.
fn server(host: &str, port: u16) -> String {
    format!("{}:{port}", host.trim())
}

#[cfg(test)]
mod tests;
