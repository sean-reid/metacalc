//! The stack of a call at its deepest write, read from the writes the call made to it and nothing put into it: the words
//! from the caller's return address to the lowest byte written, each classed by what pushed it, with the routine that made
//! the deepest write.

use crate::app::Built;
use crate::page_labels::Table;
use crate::realos::BASE;
use crate::rig::*;
use mcemu::Write;

/// What a word of the stack holds, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// The return address of the call the test's driver made.
    Caller,
    /// A far call still open: the saved page word and the return into far_cross, 4 bytes, from the page named to the
    /// page of the frames that follow.
    Crossing(String),
    /// A return address: the routine the call is in and the routine called.
    Ret(String, String),
    /// A word that is no return address, a register pushed.
    Data(u16),
    /// The lowest byte, when the depth is odd.
    Byte(u8),
}

pub struct Chain {
    pub bytes: u16,
    /// The page's role and the routine of the first instruction that wrote the lowest byte.
    pub deepest: String,
    pub frames: Vec<Frame>,
}

impl Chain {
    /// The crossings open at the deepest point, as "from>to".
    pub fn crossings(&self) -> Vec<&str> {
        self.frames
            .iter()
            .filter_map(|f| match f {
                Frame::Crossing(c) => Some(c.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The routine that wrote the lowest byte with the far calls open there: "place[from>to,..]".
    pub fn way(&self) -> String {
        format!("{}[{}]", self.deepest, self.crossings().join(","))
    }

    /// The chain as one line, oldest first.
    pub fn line(&self) -> String {
        let part = |f: &Frame| match f {
            Frame::Caller => "caller".to_string(),
            Frame::Crossing(c) => format!("[{c}]"),
            Frame::Ret(site, callee) => format!("{site}>{callee}"),
            Frame::Data(w) => format!("{w:04X}"),
            Frame::Byte(b) => format!("{b:02X}"),
        };
        let all: Vec<String> = self.frames.iter().map(part).collect();
        format!(
            "{} bytes, deepest in {}: {}",
            self.bytes,
            self.deepest,
            all.join(" ")
        )
    }
}

const LOW: u16 = STACK_TOP - STACK_ROOM;

/// The stack's bytes as the writes left them, by address from LOW.
struct Shadow([u8; STACK_ROOM as usize]);

impl Shadow {
    fn put(&mut self, w: &Write) {
        if (LOW..STACK_TOP).contains(&w.addr) {
            self.0[usize::from(w.addr - LOW)] = w.value;
        }
    }

    fn word_at(&self, addr: u16) -> u16 {
        let i = usize::from(addr - LOW);
        u16::from_le_bytes([self.0[i], self.0[i + 1]])
    }
}

/// The role of a flash page, "os" for one the app does not own.
pub fn role<'a>(tables: &[Table<'a>], page: u8) -> &'a str {
    tables.iter().find(|t| t.0 == page).map_or("os", |t| t.1)
}

/// The routine of `page` an address is in.
pub fn routine(tables: &[Table], page: u8, at: u16) -> String {
    let labels = tables.iter().find(|t| t.0 == page).map(|t| &t.2);
    let found = labels.and_then(|l| l.iter().rev().find(|e| e.0 <= at));
    found.map_or_else(|| format!("{at:04X}"), |e| e.1.clone())
}

/// The page's role and the routine an instruction is in, "os" alone for code the app does not own.
fn place(tables: &[Table], page: u8, at: u16) -> String {
    match role(tables, page) {
        "os" => "os".to_string(),
        r => format!("{r}:{}", routine(tables, page, at)),
    }
}

/// What the app's pages hold, to read a return address by the call before it.
pub struct Pages {
    images: Vec<Vec<u8>>,
    /// The address after `call far_jump` in the far call, which is on every crossing's stack.
    far_return: u16,
    far_pages: [u16; 5],
}

impl Pages {
    pub fn of(built: &Built) -> Pages {
        let images: Vec<Vec<u8>> = mcemu::decode_app(&built.file)
            .unwrap()
            .into_iter()
            .map(|p| p.to_vec())
            .collect();
        let cross = built.label("far_cross");
        let jump = built.label("far_jump").to_le_bytes();
        let at = usize::from(cross + 5 - 0x4000);
        assert_eq!(
            images[0][at..at + 3],
            [0xCD, jump[0], jump[1]],
            "far_cross calls far_jump at its sixth byte"
        );
        Pages {
            images,
            far_return: cross + 8,
            far_pages: [0, 1, 2, 3, 4].map(|n| built.label(&format!("far_page{n}"))),
        }
    }

    fn byte(&self, page: u8, at: u16) -> Option<u8> {
        let image = self.images.get(usize::from(BASE.checked_sub(page)?))?;
        image.get(usize::from(at.checked_sub(0x4000)?)).copied()
    }

    fn word(&self, page: u8, at: u16) -> Option<u16> {
        Some(u16::from_le_bytes([
            self.byte(page, at)?,
            self.byte(page, at + 1)?,
        ]))
    }

    /// What the instruction before `ret` on `page` called: a call's target, or a bcall by the id after its `rst 28h`,
    /// which the stub OS leaves `ret` pointing at and the reference OS leaves it after.
    fn callee(&self, page: u8, ret: u16) -> Option<Callee> {
        if !(0x4003..0x8000).contains(&ret) {
            return None;
        }
        let call = [0xCD, 0xC4, 0xCC, 0xD4, 0xDC, 0xE4, 0xEC, 0xF4, 0xFC];
        if call.contains(&self.byte(page, ret - 3)?) {
            return Some(Callee::Call(self.word(page, ret - 2)?));
        }
        if self.byte(page, ret - 3)? == 0xEF {
            return Some(Callee::Bcall(self.word(page, ret - 2)?, ret - 3));
        }
        (self.byte(page, ret - 1)? == 0xEF)
            .then(|| Callee::Bcall(self.word(page, ret).unwrap_or(0), ret - 1))
    }

    /// The page a far entry stub on `page` crosses to: `ld ix, routine` and `jp far_pageN`.
    fn crosses_to(&self, page: u8, stub: u16) -> Option<u8> {
        if self.byte(page, stub)? != 0xDD
            || self.byte(page, stub + 1)? != 0x21
            || self.byte(page, stub + 4)? != 0xC3
        {
            return None;
        }
        let jump = self.word(page, stub + 5)?;
        (0..5u8)
            .find(|&n| self.far_pages[usize::from(n)] == jump)
            .map(|n| BASE - n)
    }
}

enum Callee {
    Call(u16),
    Bcall(u16, u16),
}

/// The chains of a call's stack at its deepest write, from the writes to the stack the call made, in order: one for each
/// routine that wrote the lowest byte, the first to do so first, each read as the stack stood at its first such write.
pub fn chains(back: &Back, tables: &[Table], pages: &Pages) -> Vec<Chain> {
    let lowest = back
        .writes
        .iter()
        .filter(|w| (LOW..STACK_TOP).contains(&w.addr))
        .map(|w| w.addr)
        .min()
        .expect("the call used the stack");
    let mut shadow = Shadow([0; STACK_ROOM as usize]);
    let mut out: Vec<Chain> = Vec::new();
    for w in &back.writes {
        shadow.put(w);
        let page = (w.pc_physical >> 14) as u8;
        if w.addr == lowest && out.iter().all(|c| c.deepest != place(tables, page, w.pc)) {
            let at = (page, w.pc);
            out.push(at_depth(STACK_TOP - lowest, &shadow, at, tables, pages));
        }
    }
    out
}

/// The chain of the stack held in `shadow` to `bytes` deep, the instruction at (page, pc) being the one writing.
fn at_depth(
    bytes: u16,
    shadow: &Shadow,
    (page, pc): (u8, u16),
    tables: &[Table],
    pages: &Pages,
) -> Chain {
    let words: Vec<u16> = (0..bytes / 2)
        .map(|k| shadow.word_at(STACK_TOP - 2 * (k + 1)))
        .collect();
    let is_page = |hi: u16| tables.iter().any(|t| u16::from(t.0) == hi);
    let crossings: Vec<usize> = (1..words.len().saturating_sub(1))
        .filter(|&i| words[i + 1] == pages.far_return && is_page(words[i] >> 8))
        .collect();
    let from = |c: usize| (words[c] >> 8) as u8;
    // The page of the frames after each crossing: the page its stub crosses to, else the page the next crossing left.
    let to: Vec<u8> = crossings
        .iter()
        .enumerate()
        .map(|(j, &c)| {
            let stub = match pages.callee(from(c), words[c - 1]) {
                Some(Callee::Call(t)) => pages.crosses_to(from(c), t),
                _ => None,
            };
            stub.unwrap_or_else(|| crossings.get(j + 1).map_or(page, |&n| from(n)))
        })
        .collect();
    let mut frames = vec![Frame::Caller];
    let mut segment = 0;
    let mut i = 1;
    while i < words.len() {
        if crossings.get(segment) == Some(&i) {
            frames.push(Frame::Crossing(format!(
                "{}>{}",
                role(tables, from(i)),
                role(tables, to[segment])
            )));
            segment += 1;
            i += 2;
            continue;
        }
        let here = if segment == 0 { BASE } else { to[segment - 1] };
        let w = words[i];
        frames.push(match pages.callee(here, w) {
            Some(Callee::Call(target)) => {
                Frame::Ret(routine(tables, here, w - 3), routine(tables, here, target))
            }
            Some(Callee::Bcall(id, site)) => {
                Frame::Ret(routine(tables, here, site), format!("bcall {id:04X}"))
            }
            None => Frame::Data(w),
        });
        i += 1;
    }
    if bytes % 2 == 1 {
        frames.push(Frame::Byte(shadow.0[usize::from(STACK_TOP - bytes - LOW)]));
    }
    Chain {
        bytes,
        deepest: place(tables, page, pc),
        frames,
    }
}

/// For every write of the call made by an instruction on `engine_pages`, the depth the stack is at and the stub of page
/// 4 the engine call came in by, the largest depth for each stub. A write is inside an engine call when the chain has
/// a crossing from the Try page open and the instruction is not on the Try page.
pub fn deepest_in_calls(back: &Back, tables: &[Table], pages: &Pages) -> Vec<(String, Chain)> {
    let mut shadow = Shadow([0; STACK_ROOM as usize]);
    let mut best: Vec<(String, Chain)> = Vec::new();
    let try_page = tables
        .iter()
        .find(|t| t.1 == "try")
        .map(|t| t.0)
        .expect("a Try page");
    for w in &back.writes {
        shadow.put(w);
        let page = (w.pc_physical >> 14) as u8;
        if page == try_page || !(LOW..STACK_TOP).contains(&w.addr) {
            continue;
        }
        let bytes = STACK_TOP - w.addr;
        let c = at_depth(bytes, &shadow, (page, w.pc), tables, pages);
        let Some(stub) = engine_stub(&c, try_page, tables, pages, &shadow) else {
            continue;
        };
        match best.iter_mut().find(|b| b.0 == stub) {
            Some(b) => {
                if bytes > b.1.bytes {
                    b.1 = c;
                }
            }
            None => best.push((stub, c)),
        }
    }
    best
}

/// The stub of the Try page the outermost crossing from it came through: the callee of the call the return address
/// just before the crossing's words is for.
fn engine_stub(
    c: &Chain,
    try_page: u8,
    tables: &[Table],
    pages: &Pages,
    shadow: &Shadow,
) -> Option<String> {
    let mut at = 0;
    for f in &c.frames {
        let words = match f {
            Frame::Crossing(_) => 2,
            Frame::Byte(_) => 0,
            _ => 1,
        };
        if matches!(f, Frame::Crossing(x) if x.starts_with(role(tables, try_page))) {
            let before = shadow.word_at(STACK_TOP - 2 * (at as u16));
            let Callee::Call(target) = pages.callee(try_page, before)? else {
                return None;
            };
            return Some(routine(tables, try_page, target));
        }
        at += words;
    }
    None
}
