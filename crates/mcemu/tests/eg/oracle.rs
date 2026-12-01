use crate::mirror::Mirror;
use crate::rig::*;
use crate::state::State;
use mcedit::{Act, Cap, Clash, Error, GoalState, Trial};

/// The status the engine gives for the model's refusal.
pub fn status_of(error: &Error) -> u8 {
    match error {
        Error::Barred => BARRED,
        Error::NoSuchGoal => NO_GOAL,
        Error::GoalNotOpen => NOT_OPEN,
        Error::NotAnAssertion => NOT_ASSERTION,
        Error::Forward => FORWARD,
        Error::NotAHypothesis => NO_HYP,
        Error::BareUnknown => BARE,
        Error::Cap(Cap::Goals) => CAP_GOALS,
        Error::Cap(Cap::Unknowns) => CAP_UNKNOWNS,
        Error::Cap(Cap::Heap) => CAP_HEAP,
        Error::Cap(Cap::Conditions) => CAP_CONDS,
        Error::Unify(Clash::Constructor) => CONSTRUCTOR,
        Error::Unify(Clash::Occurs) => OCCURS,
        Error::Distinct(_) => DISTINCT,
        Error::TooLarge => TOO_LARGE,
        other => panic!("no status for {other:?}"),
    }
}

/// One step of a replay on both sides: the model's and the Z80's.
pub struct Both<'a, 'm> {
    pub eg: Eg,
    pub trial: Trial<'a>,
    pub mirror: &'m Mirror<'a>,
    pub steps: usize,
    pub label: String,
    pub log_at: u16,
    pub screen: Option<u32>,
    pub thorough: bool,
    /// The address of the barred hook passed to eg_apply, 0 for none.
    pub hook: u16,
    /// No comparison is made: a run that only measures.
    pub quiet: bool,
    /// The T-states of the engine's start and of the last step.
    pub start_spent: u32,
    pub spent: u32,
    /// The arity, hypothesis and pair tables as the session began, which no step may change and
    /// eg_save leaves out of the copy.
    pub constants: Vec<u8>,
}

impl<'a, 'm> Both<'a, 'm> {
    pub fn start(
        library: &[u8],
        base: u16,
        mirror: &'m Mirror<'a>,
        theorem: &str,
    ) -> Option<Both<'a, 'm>> {
        Both::start_in(Eg::new(library, base), mirror, theorem)
    }

    /// Like `start` on a machine that has run before: its workspace is overwritten first.
    pub fn start_in(mut eg: Eg, mirror: &'m Mirror<'a>, theorem: &str) -> Option<Both<'a, 'm>> {
        let id = mirror.db.find(theorem).unwrap();
        let mut trial = Trial::start(mirror.catalog.clone(), id).ok()?;
        trial.set_finish(false);
        eg.rig.poke(eg.base, &vec![0x5A; k("EG_SIZE")]);
        let regs = eg.regs(0xA5, mirror.number(theorem) as u16);
        let started = eg.call("EG_START", regs);
        assert_eq!(started.status(), OK, "start {theorem}");
        eg.rig.poke(LOG_AT, &[0x77; EG_LOG_MAX]);
        assert_eq!(eg.log_start(LOG_AT), OK, "log start {theorem}");
        let constants = State::read(&mut eg).constants();
        Some(Both {
            constants,
            log_at: LOG_AT,
            screen: None,
            thorough: true,
            hook: 0,
            quiet: false,
            start_spent: started.tstates,
            spent: 0,
            eg,
            trial,
            mirror,
            steps: 0,
            label: theorem.to_string(),
        })
    }

    /// A session the engine opened from `bytes` and the model opened from the same bytes.
    pub fn opened(mut eg: Eg, mirror: &'m Mirror<'a>, bytes: &[u8], label: &str) -> Both<'a, 'm> {
        let (trial, screen) = Trial::open(mirror.catalog.clone(), bytes).unwrap();
        let constants = State::read(&mut eg).constants();
        Both {
            constants,
            eg,
            trial,
            mirror,
            steps: 0,
            label: label.to_string(),
            log_at: LOG_AT,
            screen,
            thorough: true,
            hook: 0,
            quiet: false,
            start_spent: 0,
            spent: 0,
        }
    }

    /// Takes `step` on both sides. Returns the engine's status and the model's error, if any.
    /// The engine's entry for `act` and its HL: the assertion's number, or the hypothesis's index.
    pub fn entry_of(&self, act: Act) -> (&'static str, u16) {
        match act {
            Act::Apply(a) => ("EG_APPLY", self.mirror.catalog.number(a).unwrap() as u16),
            Act::Close(h) => {
                let at = self
                    .trial
                    .session()
                    .hypotheses()
                    .iter()
                    .position(|&(s, _)| s == h)
                    .unwrap();
                ("EG_CLOSE", at as u16)
            }
        }
    }

    pub fn step(&mut self, goal: u32, act: Act) -> (u8, Option<mcedit::Error>) {
        let (entry, regs_hl) = self.entry_of(act);
        let mut regs = self.eg.regs(goal as u8, regs_hl);
        regs.de = self.hook;
        let out = self.eg.call(entry, regs);
        self.spent = out.tstates;
        let model = match act {
            Act::Apply(a) => self.trial.apply(goal, a).map(drop),
            Act::Close(h) => self.trial.close(goal, h),
        };
        self.steps += 1;
        if model.is_ok() {
            assert_eq!(out.status(), OK, "the engine refused a step the model took");
            let word = match act {
                Act::Apply(_) => regs_hl,
                Act::Close(_) => 0x4000 | regs_hl,
            };
            assert_eq!(self.eg.log_append(self.log_at, goal as u8 | 0x80, word), OK);
            let screen = (!self.steps.is_multiple_of(3)).then_some(goal);
            assert_eq!(
                self.eg
                    .log_screen(self.log_at, screen.map_or(0xFF, |g| g as u8)),
                OK
            );
            self.screen = screen;
            let session = self.trial.session();
            let open = (0..session.goal_count() as u32)
                .filter(|&g| session.goal(g).unwrap().state == GoalState::Open)
                .count();
            assert_eq!(
                usize::from(out.de as u8),
                open,
                "E, the goals left open, after {} step {} {:?} on goal {goal} (DE was {:#06X})",
                self.label,
                self.steps,
                act,
                regs.de
            );
            assert_eq!(
                out.hl as usize,
                self.trial.work(),
                "visits of {} step {} {:?} on goal {goal}: {} conditions, {} goals, term {:?}",
                self.label,
                self.steps,
                act,
                self.trial.counts().conditions,
                self.trial.session().goal_count(),
                self.trial.session().show_goal(goal)
            );
        }
        (out.status(), model.err())
    }

    /// What a refused step must leave alone: the session's bytes and the base the entry wrote.
    pub fn snapshot(&mut self) -> (Vec<u8>, Vec<u8>) {
        let session = State::read(&mut self.eg).session();
        (session, self.eg.rig.peek(k("EG_BASE") as u16, 2))
    }

    /// Takes a step both sides refuse, for the reason `status`, and checks the session is as it was.
    pub fn refused(&mut self, goal: u32, act: Act, status: u8, ctx: &str) {
        let before = self.snapshot();
        let (got, error) = self.step(goal, act);
        let error = error.unwrap_or_else(|| panic!("{ctx}: the model took the step"));
        assert_eq!(
            (got, status_of(&error)),
            (status, status),
            "{ctx}: {error:?}"
        );
        assert!(
            self.snapshot() == before,
            "{ctx}: a refused step changed the session"
        );
        self.compare(ctx);
    }

    /// Takes a step both sides accept and compares the state.
    pub fn taken(&mut self, goal: u32, act: Act, ctx: &str) {
        let (status, error) = self.step(goal, act);
        assert_eq!((status, error), (OK, None), "{ctx}");
        self.compare(ctx);
    }

    /// Applies `label` to the newest goal, `times` times.
    pub fn chain(&mut self, label: &str, times: usize, ctx: &str) {
        let id = self.mirror.db.find(label).unwrap();
        for n in 0..times {
            let goal = self.trial.session().goal_count() as u32 - 1;
            self.taken(goal, Act::Apply(id), &format!("{ctx} {label} {n}"));
        }
    }

    /// Every field the brief names, compared after a step.
    pub fn compare(&mut self, ctx: &str) {
        if self.quiet {
            return;
        }
        let st = State::read(&mut self.eg);
        assert!(
            st.constants() == self.constants,
            "{ctx}: a step changed a table of the copy's left-out part"
        );
        let log = self.eg.log_bytes(self.log_at);
        assert_eq!(log, self.trial.save(self.screen), "{ctx}: the log's bytes");
        let session = self.trial.session();
        let store = session.store();
        let counts = self.trial.counts();
        assert_eq!(st.goals(), session.goal_count(), "{ctx}: goals");
        assert_eq!(st.unknowns(), store.meta_count(), "{ctx}: unknowns");
        assert_eq!(st.heap_used(), counts.heap, "{ctx}: heap bytes");
        assert_eq!(st.conds(), session.sizes().conditions, "{ctx}: conditions");
        assert_eq!(st.conds(), counts.conditions, "{ctx}: counted conditions");
        for (i, (a, b)) in session.condition_terms().into_iter().enumerate() {
            let (ia, ib) = st.condition(i);
            for (model, id) in [(a, ia), (b, ib)] {
                let mut want = Vec::new();
                self.mirror.resolved(store, model, &mut want);
                let mut got = Vec::new();
                match st.unknown(usize::from(id)).0 {
                    0 => got.extend([0xFF, id]),
                    bound => {
                        st.resolve(bound, &mut got);
                    }
                }
                assert_eq!(got, want, "{ctx}: condition {i}");
            }
        }
        let done = session.conditions_done();
        assert_eq!(done.len(), st.conds(), "{ctx}: conditions held");
        for (i, held) in done.iter().enumerate() {
            assert_eq!(st.condition_done(i), *held, "{ctx}: condition {i} held");
        }
        for i in st.conds()..8 * k("EG_DONE_SIZE") {
            assert!(!st.condition_done(i), "{ctx}: condition {i} marked held");
        }
        let mut open = 0;
        for g in 0..session.goal_count() {
            let goal = session.goal(g as u32).unwrap();
            let e = st.goal(g);
            let mut want = Vec::new();
            self.mirror.resolved(store, goal.term, &mut want);
            let mut got = Vec::new();
            st.resolve(e.term, &mut got);
            assert_eq!(got, want, "{ctx}: goal {g}'s term");
            z80_resolves(&mut self.eg, ctx, e.term, &want);
            assert_eq!(
                self.eg.goal_at(g as u8),
                (OK, self.eg.base + (k("EG_GOALS") + 7 * g) as u16),
                "{ctx}: goal {g}'s entry"
            );
            match goal.state {
                GoalState::Open => {
                    open += 1;
                    assert_eq!(e.state, 0, "{ctx}: goal {g} open");
                }
                GoalState::Applied {
                    assertion,
                    metas,
                    first,
                } => {
                    assert_eq!(e.state, 1, "{ctx}: goal {g} applied");
                    assert_eq!(
                        usize::from(e.number),
                        self.mirror.catalog.number(assertion).unwrap(),
                        "{ctx}: goal {g}'s assertion"
                    );
                    assert_eq!(
                        u32::from(e.first_unknown),
                        metas,
                        "{ctx}: goal {g} first unknown"
                    );
                    assert_eq!(
                        u32::from(e.first_child),
                        first,
                        "{ctx}: goal {g} first child"
                    );
                    assert_eq!(
                        e.children,
                        session.children(g as u32).len(),
                        "{ctx}: children"
                    );
                }
                GoalState::Closed { hyp } => {
                    assert_eq!(e.state, 2, "{ctx}: goal {g} closed");
                    let at = session
                        .hypotheses()
                        .iter()
                        .position(|&(s, _)| s == hyp)
                        .unwrap();
                    assert_eq!(usize::from(e.number), at, "{ctx}: goal {g}'s hypothesis");
                }
            }
        }
        assert_eq!(st.byte("V_NOPEN"), open, "{ctx}: open goals");
        let (status, out) = self.eg.counts();
        let want = (
            session.goal_count(),
            store.meta_count(),
            open,
            session.sizes().conditions,
            counts.heap,
        );
        assert_eq!(status, OK);
        let got = (
            usize::from(out.bc >> 8),
            usize::from(out.bc as u8),
            usize::from(out.de >> 8),
            usize::from(out.de as u8),
            usize::from(out.hl),
        );
        assert_eq!(got, want, "{ctx}: the counts");
        z80_follows(&mut self.eg, &self.trial, self.thorough, ctx);
        for m in 0..store.meta_count() {
            let (bound, var) = st.unknown(m);
            assert_eq!(
                bound != 0,
                !store.is_unbound(m as u32),
                "{ctx}: unknown {m} bound"
            );
            let node = store.meta_term(m as u32).unwrap();
            let mut want = Vec::new();
            self.mirror.resolved(store, node, &mut want);
            let mut got = Vec::new();
            if bound == 0 {
                got.extend([0xFF, m as u8]);
            } else {
                st.resolve(bound, &mut got);
            }
            assert_eq!(want, got, "{ctx}: unknown {m}");
            if self.thorough && bound != 0 {
                z80_resolves(&mut self.eg, ctx, bound, &want);
            }
            assert_eq!(
                Some(self.mirror.typecode(var)),
                store.meta_typecode(m as u32),
                "{ctx}: unknown {m}'s typecode"
            );
        }
    }
}

/// eg_resolve of the term at `offset` gives `want`, no more bytes than that and one fewer
/// byte of room is refused.
fn z80_resolves(eg: &mut Eg, ctx: &str, offset: usize, want: &[u8]) {
    if want.len() > usize::from(TERM_MAX) {
        let (status, _) = eg.resolve(offset, TERM_MAX);
        assert_eq!(status, TOO_LARGE, "{ctx}: a term past the room");
        return;
    }
    eg.rig.poke(TERM_AT, &[0x77; TERM_MAX as usize + 8]);
    let (status, got) = eg.resolve(offset, TERM_MAX);
    assert_eq!(
        (status, &got[..]),
        (OK, want),
        "{ctx}: eg_resolve at {offset}"
    );
    let past = eg.rig.peek(TERM_AT + want.len() as u16, 8);
    assert_eq!(past, [0x77; 8], "{ctx}: eg_resolve wrote past the term");
}

/// eg_following against the model's, after each goal on a thorough run and after none and the
/// goal last stepped otherwise.
fn z80_follows(eg: &mut Eg, trial: &Trial, thorough: bool, ctx: &str) {
    let count = trial.session().goal_count();
    let mut afters: Vec<Option<u32>> = vec![None, Some(count as u32 - 1)];
    if thorough {
        afters.extend((0..count as u32).map(Some));
        afters.push(Some(count as u32 + 3));
    }
    for after in afters {
        let want = trial.following(after);
        let (status, got) = eg.following(after.map_or(0xFF, |a| a as u8));
        assert_eq!(status, OK, "{ctx}: following {after:?}");
        assert_eq!(
            (got != 0xFF).then_some(u32::from(got)),
            want,
            "{ctx}: following {after:?}"
        );
    }
}
