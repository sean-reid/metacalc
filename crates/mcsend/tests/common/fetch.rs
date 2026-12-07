//! The scripted calculator's saved proofs and the answers to the request for one. The layout of
//! the variable request, the header and the content comes from the tilibs source (libticalcs,
//! calc_84p.cc and dusb_cmd.cc), read for the field order, and from the brief of the sender.

use super::*;
use mcsend::fetch::{Selection, fetch_proofs};
use mcsend::session::Session;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// How the directory listing shows a variable.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Listed {
    Full,
    NoSize,
    NoType,
    /// Neither a size nor a type.
    Neither,
    /// The archived attribute carries these bytes.
    ArchivedAs(&'static [u8]),
}

/// A variable the calculator holds: the bytes of the whole variable, own size word first.
#[derive(Clone)]
pub struct Var {
    pub name: String,
    pub kind: u8,
    pub archived: bool,
    pub version: u8,
    pub content: Vec<u8>,
    /// Bytes after the variable in the content packet.
    pub trailing: usize,
    pub listed: Listed,
    /// The size the listing gives, where the content's length is not it.
    pub listed_size: Option<u32>,
}

impl Var {
    /// An AppVar holding `data` behind its size word.
    pub fn appvar(name: &str, archived: bool, data: &[u8]) -> Var {
        let mut content = (data.len() as u16).to_le_bytes().to_vec();
        content.extend_from_slice(data);
        Var {
            name: name.into(),
            kind: 0x15,
            archived,
            version: 0,
            content,
            trailing: 0,
            listed: Listed::Full,
            listed_size: None,
        }
    }

    /// A variable of another type, for the listing to hold and the sender to leave alone.
    pub fn other(name: &str, kind: u8) -> Var {
        Var {
            kind,
            ..Var::appvar(name, false, &[1, 2, 3])
        }
    }
}

/// What goes wrong when the sender asks for the variable of this name.
#[derive(Clone, Copy)]
pub enum Fault {
    ErrorForHeader(u16),
    ErrorForContent(u16),
    HeaderFor(&'static str),
    /// The content lacks its last bytes.
    ShortContent(usize),
    /// The content's own size word reads this.
    SizeWord(u16),
    NoSizeAttr,
    /// The header carries the size and nothing else.
    OnlySize,
    DisconnectAfterHeader,
    DisconnectAfterFirstRaw,
    SilentContent,
    /// An end of transmission where the header is due.
    EotForHeader,
    /// A second header where the content is due.
    SecondHeader,
    /// The header's attribute of this id carries these bytes.
    Attr(u16, &'static [u8]),
}

#[derive(Default)]
pub struct Fetch {
    /// Only the ping, the parameter request, the directory request and the variable request are
    /// accepted.
    pub read_only: bool,
    pub vars: Vec<Var>,
    pub fault: Option<(String, Fault)>,
    /// The names asked for, in order.
    pub requested: Vec<String>,
    /// The raw packets each content went out in.
    pub content_raws: Vec<usize>,
    /// The bytes of the virtual packet a deaf calculator is being sent.
    pub(super) deaf_vbuf: Vec<u8>,
}

impl Calc {
    /// A calculator that holds `vars` after its app and its variable, and takes only reads.
    pub fn with_vars(vars: Vec<Var>) -> Calc {
        Calc {
            fetch: Fetch {
                read_only: true,
                vars,
                ..Fetch::default()
            },
            ..Calc::default()
        }
    }

    pub fn failing(mut self, name: &str, fault: Fault) -> Calc {
        self.fetch.fault = Some((name.into(), fault));
        self
    }
}

fn attr(out: &mut Vec<u8>, id: u16, value: &[u8]) {
    out.extend_from_slice(&id.to_be_bytes());
    out.push(0);
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value);
}

fn header(name: &str, attrs: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut h = vec![0, name.len() as u8];
    h.extend_from_slice(name.as_bytes());
    h.push(0);
    h.extend_from_slice(&(attrs.len() as u16).to_be_bytes());
    for (id, value) in attrs {
        attr(&mut h, *id, value);
    }
    h
}

impl Peer {
    pub(super) fn guard_read_only(&self, kind: u16) {
        assert!(
            !self.cfg.fetch.read_only || matches!(kind, 0x0001 | 0x0007 | 0x0009 | 0x000C),
            "the sender wrote the virtual packet {kind:#06x} to a calculator it may only read"
        );
    }

    /// Looks at what the sender writes to a calculator that answers nothing.
    pub(super) fn guard_deaf(&mut self, data: &[u8]) {
        if !self.cfg.fetch.read_only || !matches!(data[4], 3 | 4) {
            return;
        }
        self.cfg.fetch.deaf_vbuf.extend_from_slice(&data[5..]);
        let seen = &self.cfg.fetch.deaf_vbuf;
        if seen.len() >= 6 {
            let kind = be16(&seen[4..]) as u16;
            self.guard_read_only(kind);
        }
        if data[4] == 4 {
            self.cfg.fetch.deaf_vbuf.clear();
        }
    }

    /// The listing's entries for the variables, after the app and the variable of `Calc`.
    pub(super) fn queue_vars(&mut self) {
        for var in self.cfg.fetch.vars.clone() {
            let mut name = var.name.clone().into_bytes();
            name.extend(std::iter::repeat_n(0, self.cfg.pad_listing));
            let name = String::from_utf8(name).unwrap();
            let mut attrs = Vec::new();
            if !matches!(var.listed, Listed::NoSize | Listed::Neither) {
                let size = var.listed_size.unwrap_or(var.content.len() as u32);
                attrs.push((1, size.to_be_bytes().to_vec()));
            }
            if !matches!(var.listed, Listed::NoType | Listed::Neither) {
                attrs.push((2, vec![0xF0, 0x07, 0x00, var.kind]));
            }
            attrs.push((
                3,
                match var.listed {
                    Listed::ArchivedAs(bytes) => bytes.to_vec(),
                    _ => vec![u8::from(var.archived)],
                },
            ));
            self.queue(0x000A, &header(&name, &attrs));
        }
    }

    pub(super) fn var_request(&mut self, data: Vec<u8>) {
        let n = self.events.len();
        assert!(
            n >= 4
                && self.events[n - 3..] == ["reconnect", "negotiate", "ping"]
                && matches!(self.events[n - 4], "dir" | "var"),
            "the variable request came on a link not reopened and begun since the last listing or variable: {:?}",
            self.events
        );
        assert_eq!(data[0], 0, "folder length");
        let nl = data[1] as usize;
        assert_eq!(data.len(), 2 + nl + 26, "variable request length");
        let name = String::from_utf8(data[2..2 + nl].to_vec()).unwrap();
        assert_eq!(
            &data[2 + nl..],
            [
                &[0u8][..],
                &[1, 0xFF, 0xFF, 0xFF, 0xFF],
                &[0, 3, 0, 3, 0, 8, 0, 1],
                &[0, 1, 0, 0x11, 0, 4, 0xF0, 0x07, 0, 0x15],
                &[0, 0],
            ]
            .concat(),
            "variable request fields"
        );
        let var = self
            .cfg
            .fetch
            .vars
            .iter()
            .find(|v| v.name == name)
            .unwrap_or_else(|| panic!("{name} was requested and the calculator does not hold it"))
            .clone();
        assert_eq!(var.kind, 0x15, "a variable of another type was requested");
        self.events.push("var");
        self.cfg.fetch.requested.push(name.clone());
        self.deaf = true;
        let fault = self
            .cfg
            .fetch
            .fault
            .as_ref()
            .filter(|(n, _)| *n == name)
            .map(|(_, f)| *f);
        let size = (var.content.len() as u32).to_be_bytes().to_vec();
        let mut attrs = vec![
            (3, vec![u8::from(var.archived)]),
            (8, vec![0, 0, 0, var.version]),
            (1, size),
        ];
        let mut shown = name.clone();
        match fault {
            Some(Fault::NoSizeAttr) => attrs.retain(|(id, _)| *id != 1),
            Some(Fault::OnlySize) => attrs.retain(|(id, _)| *id == 1),
            Some(Fault::HeaderFor(other)) => shown = other.into(),
            Some(Fault::Attr(id, bytes)) => {
                for attr in attrs.iter_mut().filter(|a| a.0 == id) {
                    attr.1 = bytes.to_vec();
                }
            }
            Some(Fault::EotForHeader) => {
                self.queue(0xDD00, &[]);
                return;
            }
            Some(Fault::ErrorForHeader(code)) => {
                self.queue(0xEE00, &code.to_be_bytes());
                self.aborted = true;
                return;
            }
            _ => {}
        }
        self.queue(0x000A, &header(&shown, &attrs));
        let mut content = var.content.clone();
        content.extend(std::iter::repeat_n(0xEE, var.trailing));
        match fault {
            Some(Fault::ShortContent(n)) => content.truncate(content.len() - n),
            Some(Fault::SizeWord(word)) => content[..2].copy_from_slice(&word.to_le_bytes()),
            _ => {}
        }
        match fault {
            Some(Fault::ErrorForContent(code)) => {
                self.queue(0xEE00, &code.to_be_bytes());
                self.aborted = true;
            }
            Some(Fault::DisconnectAfterHeader) => self.out.push_back(Out::Disconnect),
            Some(Fault::DisconnectAfterFirstRaw) => {
                let mut packets = raw_packets(
                    0x000D,
                    &content,
                    self.cfg.alloc as usize,
                    self.cfg.empty_last_raw,
                );
                assert!(
                    packets.len() > 1,
                    "the content must span several raw packets"
                );
                packets.truncate(1);
                self.out.push_back(Out::Packet {
                    bytes: packets.remove(0),
                    data: true,
                });
                self.out.push_back(Out::Disconnect);
            }
            Some(Fault::SilentContent) => {}
            Some(Fault::SecondHeader) => self.queue(0x000A, &header(&shown, &attrs)),
            _ => {
                let raws = raw_packets(
                    0x000D,
                    &content,
                    self.cfg.alloc as usize,
                    self.cfg.empty_last_raw,
                )
                .len();
                self.cfg.fetch.content_raws.push(raws);
                self.queue(0x000D, &content);
            }
        }
    }

    pub fn requested(&self) -> &[String] {
        &self.cfg.fetch.requested
    }

    pub fn content_raws(&self) -> &[usize] {
        &self.cfg.fetch.content_raws
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A directory of its own, removed when it goes out of scope.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        let dir = std::env::temp_dir().join(format!(
            "mcsend-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The names in the directory, sorted.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    pub fn read(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.0.join(name)).unwrap()
    }

    pub fn write(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(name), bytes).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Fetched {
    pub result: Result<(), Error>,
    pub peer: Peer,
    pub stdout: String,
}

/// Runs the whole fetch against `cfg`, with the default timeout of two minutes.
pub fn fetch(cfg: Calc, selection: &Selection, dir: &Path, overwrite: bool) -> Fetched {
    let mut peer = Peer::new(cfg);
    let mut out = Vec::new();
    let result = {
        let mut session = Session::new(&mut peer, Duration::from_secs(120));
        fetch_proofs(&mut session, selection, dir, overwrite, &mut out)
    };
    Fetched {
        result,
        peer,
        stdout: String::from_utf8(out).unwrap(),
    }
}

/// The `.8xv` file of one AppVar written out from the layout in the `mc8xv` module document, so a
/// test does not compare the writer with itself.
pub fn expected_file(name: &str, version: u8, archived: bool, data: &[u8]) -> Vec<u8> {
    let size = (data.len() + 2) as u16;
    let mut entry = vec![0x0D, 0x00];
    entry.extend_from_slice(&size.to_le_bytes());
    entry.push(0x15);
    let mut padded = name.as_bytes().to_vec();
    padded.resize(8, 0);
    entry.extend_from_slice(&padded);
    entry.extend_from_slice(&[version, if archived { 0x80 } else { 0x00 }]);
    entry.extend_from_slice(&size.to_le_bytes());
    entry.extend_from_slice(&(data.len() as u16).to_le_bytes());
    entry.extend_from_slice(data);
    let mut file = b"**TI83F*\x1A\x0A\x00".to_vec();
    let mut comment = b"metacalc saved proof".to_vec();
    comment.resize(42, 0);
    file.extend_from_slice(&comment);
    file.extend_from_slice(&(entry.len() as u16).to_le_bytes());
    file.extend_from_slice(&entry);
    let sum = entry
        .iter()
        .fold(0u16, |s, &b| s.wrapping_add(u16::from(b)));
    file.extend_from_slice(&sum.to_le_bytes());
    file
}

/// Bytes that tell their position apart, `len` of them.
pub fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 31 + i / 256) as u8).collect()
}

pub const LISTED: [&str; 6] = ["negotiate", "ping", "params", "negotiate", "ping", "dir"];

pub fn one(name: &str) -> Selection {
    Selection::One(name.into())
}

pub fn three() -> Vec<Var> {
    vec![
        Var::appvar("MP0001", false, &[1; 6]),
        Var::appvar("MP0002", true, &[2; 7]),
        Var::appvar("MP0003", false, &[3; 8]),
    ]
}

/// The error a fetch ended with, whatever it had written.
pub fn failure(o: &Fetched) -> &Error {
    o.result.as_ref().expect_err("the fetch succeeded")
}

/// The error of a fetch that wrote nothing to standard output.
pub fn failed(o: &Fetched) -> &Error {
    assert_eq!(o.stdout, "");
    failure(o)
}

pub fn says(error: &Error, words: &[&str]) {
    let text = error.to_string();
    for word in words {
        assert!(text.contains(word), "{word:?} is not in {text:?}");
    }
}

pub fn nothing_written(dir: &TempDir) {
    assert_eq!(dir.names(), Vec::<String>::new());
}
