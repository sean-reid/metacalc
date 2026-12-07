//! What a send needs of the calculator: its model, the directory listing, and the transfer.

use crate::error::Error;
use crate::message::{
    ATTR_ARCHIVED, ATTR_VAR_SIZE, ATTR_VAR_TYPE, PARAM_FREE_FLASH, PARAM_PRODUCT_NAME,
    PARAM_PRODUCT_NUMBER, TYPE_APP, TYPE_APPVAR, archived_flag, be_number, dir_request,
    param_request, parse_params, parse_var_header, request_to_send_app,
};
use crate::packet::vtype;
use crate::session::{Session, into_expected};
use crate::text::show;
use crate::tifile::App;
use crate::transport::Transport;

/// The most entries a listing may hold: the 1.5 MiB of archive at 12 bytes for the smallest
/// variable is about 131,000, and the RAM adds about 2,000, rounded up to leave room.
pub const MAX_LISTING: usize = 200_000;

/// Product number of the 84 Plus family in the parameter data.
pub const PRODUCT_84_PLUS: u64 = 0x0A;

#[derive(Debug)]
pub struct Info {
    pub product: u64,
    pub name: String,
    pub free_flash: Option<u64>,
}

/// Asks for the model and the free flash. The session must have begun.
pub fn info<T: Transport>(session: &mut Session<T>) -> Result<Info, Error> {
    let ids = [PARAM_PRODUCT_NUMBER, PARAM_PRODUCT_NAME, PARAM_FREE_FLASH];
    session.send_virtual(vtype::PARAM_REQUEST, &param_request(&ids), &mut |_| {})?;
    let params = parse_params(&session.expect(vtype::PARAM_DATA)?)?;
    let value = |id: u16| {
        params
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.value.as_deref())
    };
    let product = value(PARAM_PRODUCT_NUMBER)
        .and_then(be_number)
        .ok_or_else(|| Error::Protocol("no product number".into()))?;
    let name = value(PARAM_PRODUCT_NAME)
        .map(|v| {
            String::from_utf8_lossy(v)
                .trim_end_matches('\0')
                .to_string()
        })
        .unwrap_or_default();
    Ok(Info {
        product,
        name,
        free_flash: value(PARAM_FREE_FLASH).and_then(be_number),
    })
}

/// Begins the link, asks for the model and refuses any but the TI-84 Plus family.
pub fn identify<T: Transport>(session: &mut Session<T>) -> Result<Info, Error> {
    session.begin()?;
    let info = info(session)?;
    if info.product != PRODUCT_84_PLUS {
        let name = if info.name.is_empty() {
            "an unknown model"
        } else {
            &info.name
        };
        return Err(Error::WrongModel(format!(
            "this calculator is {}; mcsend works with the TI-84 Plus and TI-84 Plus Silver Edition",
            show(name)
        )));
    }
    Ok(info)
}

/// One entry of the calculator's directory listing.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// The last byte of the type attribute.
    pub kind: Option<u8>,
    pub size: Option<u64>,
    pub archived: bool,
}

/// Reads the directory listing to its end of transmission and gives each entry to `keep`, which
/// returns what to remember of it. The session must have begun.
pub fn listing<T: Transport, R>(
    session: &mut Session<T>,
    mut keep: impl FnMut(Entry) -> Result<Option<R>, Error>,
) -> Result<Vec<R>, Error> {
    session.send_virtual(
        vtype::DIR_REQUEST,
        &dir_request(&[ATTR_VAR_SIZE, ATTR_VAR_TYPE, ATTR_ARCHIVED]),
        &mut |_| {},
    )?;
    let mut kept = Vec::new();
    let mut received = 0usize;
    loop {
        let packet = session.recv_virtual()?;
        if packet.kind == vtype::EOT {
            return Ok(kept);
        }
        received += 1;
        if received > MAX_LISTING {
            return Err(Error::Protocol(format!(
                "the listing holds more than {MAX_LISTING} entries, more than a calculator can; it is dropped"
            )));
        }
        let header = parse_var_header(&into_expected(packet, vtype::VAR_HEADER)?)?;
        let value = |id: u16| {
            header
                .attrs
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.value.as_deref())
        };
        let entry = Entry {
            kind: value(ATTR_VAR_TYPE).and_then(|v| v.last().copied()),
            size: value(ATTR_VAR_SIZE).and_then(be_number),
            archived: archived_flag(value(ATTR_ARCHIVED)),
            name: header.name.clone(),
        };
        kept.extend(keep(entry)?);
    }
}

/// Names of the apps installed on the calculator. The session must have begun.
pub fn installed_apps<T: Transport>(session: &mut Session<T>) -> Result<Vec<String>, Error> {
    listing(
        session,
        |e| Ok((e.kind == Some(TYPE_APP)).then_some(e.name)),
    )
}

/// The installed apps one to a line, or a line that says there are none.
pub fn describe_apps(apps: &[String]) -> String {
    if apps.is_empty() {
        return "no apps installed".to_string();
    }
    apps.iter().map(|a| show(a)).collect::<Vec<_>>().join("\n")
}

/// A saved proof as the listing gives it.
#[derive(Debug, PartialEq, Eq)]
pub struct Proof {
    pub name: String,
    pub size: u64,
    pub archived: bool,
}

/// Whether `name` is MP and four upper-case hex digits.
pub fn is_proof_name(name: &str) -> bool {
    name.strip_prefix("MP").is_some_and(|digits| {
        digits.len() == 4
            && digits
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    })
}

fn proof_of(entry: Entry) -> Result<Option<Proof>, Error> {
    if !is_proof_name(&entry.name) {
        return Ok(None);
    }
    let missing =
        |what: &str| Error::Protocol(format!("the listing gives no {what} for {}", entry.name));
    match entry.kind.ok_or_else(|| missing("type"))? {
        TYPE_APPVAR => Ok(Some(Proof {
            size: entry.size.ok_or_else(|| missing("size"))?,
            archived: entry.archived,
            name: entry.name,
        })),
        _ => Ok(None),
    }
}

/// The saved proofs on the calculator, in the order it lists them. The session must have begun.
/// A listing that names the same proof twice is a protocol error.
pub fn saved_proofs<T: Transport>(session: &mut Session<T>) -> Result<Vec<Proof>, Error> {
    let mut seen = std::collections::HashSet::new();
    listing(session, |entry| {
        let Some(proof) = proof_of(entry)? else {
            return Ok(None);
        };
        if !seen.insert(proof.name.clone()) {
            return Err(Error::Protocol(format!(
                "the listing names {} twice",
                proof.name
            )));
        }
        Ok(Some(proof))
    })
}

/// Sends the app and stops after the end of transmission, as the calculator says nothing more.
/// A failure from the first content packet on is wrapped in `Error::Send`.
/// The session must have begun. `progress` gets the bytes of the app image acknowledged so far.
pub fn send_app<T: Transport>(
    session: &mut Session<T>,
    app: &App,
    progress: &mut dyn FnMut(usize),
) -> Result<(), Error> {
    let image = app.image();
    let request = request_to_send_app(&app.name, image.len() as u32);
    session.send_virtual(vtype::REQUEST_TO_SEND, &request, &mut |_| {})?;
    session.expect(vtype::DATA_ACK).map_err(|e| match e {
        Error::Calculator(code) => Error::Refused {
            code,
            name: app.name.clone(),
            short: None,
        },
        other => other,
    })?;
    let mut content = || {
        session.send_virtual(vtype::VAR_CONTENT, &image, progress)?;
        session.expect(vtype::DATA_ACK)?;
        session.send_virtual(vtype::EOT, &[], &mut |_| {})
    };
    content().map_err(|e| Error::Send(Box::new(e)))
}
