#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
#include <time.h>

#include "scancodes.h"
#include "tilem.h"
#include "z80.h"
#include "xz/xz.h"
#include "watch.h"

void *tilem_malloc(size_t s) { void *p = malloc(s); if (!p) abort(); return p; }
void *tilem_malloc0(size_t s) { void *p = calloc(1, s); if (!p) abort(); return p; }
/* The core's LCD read can run one byte past the memory block it allocates here. */
#define SLACK 16
void *tilem_malloc_atomic(size_t s) { return tilem_malloc0(s + SLACK); }
void *tilem_try_malloc(size_t s) { return malloc(s); }
void *tilem_try_malloc0(size_t s) { return calloc(1, s); }
void *tilem_try_malloc_atomic(size_t s) { return calloc(1, s + SLACK); }
void *tilem_realloc(void *p, size_t s) { return realloc(p, s); }
void tilem_free(void *p) { free(p); }
const char *tilem_gettext(const char *s) { return s; }

void tilem_message(TilemCalc *c, const char *m, ...) { (void)c; (void)m; }

void tilem_warning(TilemCalc *c, const char *m, ...)
{
	va_list a;
	(void)c;
	va_start(a, m);
	fputs("tilem: ", stderr);
	vfprintf(stderr, m, a);
	fputc('\n', stderr);
	va_end(a);
}

void tilem_internal(TilemCalc *c, const char *m, ...)
{
	va_list a;
	(void)c;
	va_start(a, m);
	fputs("tilem internal: ", stderr);
	vfprintf(stderr, m, a);
	fputc('\n', stderr);
	va_end(a);
}

#define ENTRY 0x4000
#define BOOT_LIMIT 1000000
/* The core reports an opcode as prefix and byte (DDCB0076 for bit 6,(ix+0)) and DD 76 and FD 76 as 76; the whole word must match. */
#define OP_HALT 0x76
#define OP_MASK 0xffffffffu
#define STUB_END 0x4000

/* Where the stub keeps its heap end and the two words the gap routines leave, and what the stub
   puts in the memory it opens or frees. */
typedef struct {
	uint16_t heap_end;
	uint16_t start;
	uint16_t len;
	uint8_t value;
} McFill;

/* A HALT ends a run unless interrupts are on and it is not the stub's own: the app wakes from it. */
static int halt_stops(TilemCalc *calc, dword op, void *data)
{
	(void)op;
	(void)data;
	return !calc->z80.r.iff1 || (uint16_t)(calc->z80.r.pc.w.l - 1) < STUB_END;
}

/* The calculator has one spare RAM page for 82h to 87h; the core models six. */
#define SPARE_FIRST 0x82
#define SPARE_LAST 0x87

static void alias_spare_pages(TilemCalc *calc)
{
	int i;

	for (i = 1; i < 4; i++)
		if (calc->mempagemap[i] > SPARE_FIRST && calc->mempagemap[i] <= SPARE_LAST)
			calc->mempagemap[i] = SPARE_FIRST;
}

/* The core holds the LCD busy for a fixed count of CPU clocks, 50 at 6 MHz. The controller takes a fixed time, so the count scales with the clock. */
#define LCD_BUSY_BASE_KHZ 6000

static dword lcd_busy_expiry(TilemCalc *calc)
{
	if (!calc->lcd.busy)
		return 0;
	return calc->z80.clock + tilem_z80_get_timer_clocks(calc, TILEM_TIMER_LCD_DELAY);
}

static int is_lcd_port(dword port)
{
	return (port & 0xff & 0xfc) == 0x10;
}

/* One write to port 1, 3 or 4 and the CPU clock when it ran. */
typedef struct {
	uint32_t clock;
	uint8_t port;
	uint8_t value;
} McPortWrite;

#define PORT_LOG 16384

/* One access to the LCD ports, 10h to 13h, or write to the speed port, 20h, with the CPU clock when it ran; the record is kept only while tracing. */
typedef struct {
	uint32_t clock;
	uint8_t port;
	uint8_t value;
	uint8_t write;
	uint8_t pad;
} McLcdAccess;

#define LCD_LOG 65536

/* What the harness keeps for each machine: the set of values written to ports 5, 6 and 7 since its
   last run began, whether the LCD busy bit is forced on, and the emulated time the clock ports
   report. Found by the core's pointer. */
typedef struct {
	TilemCalc *calc;
	uint8_t banks[3][32];
	int stuck;
	double us;
	dword clock_at_bank;
	McWatch *watch;
	McPortWrite ports[PORT_LOG];
	size_t nports;
	dword busy_window;
	McLcdAccess *lcd_log;
	size_t nlcd;
	McFill fill;
} McState;

#define MAX_MACHINES 512
static McState states[MAX_MACHINES];
static pthread_mutex_t states_lock = PTHREAD_MUTEX_INITIALIZER;
static _Thread_local McState *last_state;

static McState *state_of(TilemCalc *calc)
{
	int i;

	if (last_state && last_state->calc == calc)
		return last_state;
	pthread_mutex_lock(&states_lock);
	for (i = 0; i < MAX_MACHINES; i++)
		if (states[i].calc == calc) {
			last_state = &states[i];
			break;
		}
	pthread_mutex_unlock(&states_lock);
	return i < MAX_MACHINES ? &states[i] : NULL;
}

static uint16_t ram_word(TilemCalc *calc, uint16_t addr)
{
	return calc->mem[calc->hw.mem_ltop(calc, addr)] | calc->mem[calc->hw.mem_ltop(calc, (uint16_t)(addr + 1))] << 8;
}

static void fill_bytes(TilemCalc *calc, uint16_t from, uint16_t n, uint8_t value)
{
	uint32_t i;

	for (i = 0; i < n; i++)
		calc->mem[calc->hw.mem_ltop(calc, (uint16_t)(from + i))] = value;
}

/* Runs at the tail of the stub's gap opener, after the heap end has risen: the gap is the bytes
   at the start word. It costs no emulated time. */
static int fill_gap(TilemCalc *calc, dword addr, void *data)
{
	McFill *f = &state_of(calc)->fill;

	(void)addr;
	(void)data;
	fill_bytes(calc, ram_word(calc, f->start), ram_word(calc, f->len), f->value);
	return 0;
}

/* Runs at the tail of the stub's gap closer, after the heap end has fallen: the freed bytes
   are the length word's count from the new end. */
static int fill_freed(TilemCalc *calc, dword addr, void *data)
{
	McFill *f = &state_of(calc)->fill;

	(void)addr;
	(void)data;
	fill_bytes(calc, ram_word(calc, f->heap_end), ram_word(calc, f->len), f->value);
	return 0;
}

/* A window set with mcemu_set_lcd_busy_window replaces the core's 50 clocks, then scales like it. */
static void scale_lcd_busy(TilemCalc *calc, dword before)
{
	dword after = lcd_busy_expiry(calc);
	McState *st = state_of(calc);
	dword window = st && st->busy_window ? st->busy_window : after - calc->z80.clock;

	if (after == before || (calc->z80.clockspeed == LCD_BUSY_BASE_KHZ && window == after - calc->z80.clock))
		return;
	tilem_z80_set_timer(calc, TILEM_TIMER_LCD_DELAY, window * calc->z80.clockspeed / LCD_BUSY_BASE_KHZ, 0, 0);
}

static void claim_state(TilemCalc *calc)
{
	int i;

	pthread_mutex_lock(&states_lock);
	for (i = 0; i < MAX_MACHINES && states[i].calc; i++)
		;
	if (i == MAX_MACHINES)
		abort();
	memset(&states[i], 0, sizeof states[i]);
	states[i].calc = calc;
	states[i].clock_at_bank = calc->z80.clock;
	pthread_mutex_unlock(&states_lock);
}

static void release_state(TilemCalc *calc)
{
	McState *st = state_of(calc);

	if (st) {
		free(st->lcd_log);
		mc_watch_free(calc, st->watch);
		pthread_mutex_lock(&states_lock);
		st->calc = NULL;
		pthread_mutex_unlock(&states_lock);
	}
	last_state = NULL;
}

/* The emulated time is the machine's own clock converted at the speed in force while it ran, so it
   is banked before the speed changes and at every run, and the 32-bit clock cannot wrap unseen. */
static McState *bank_time(TilemCalc *calc)
{
	McState *st = state_of(calc);

	if (st) {
		st->us += (double)(dword)(calc->z80.clock - st->clock_at_bank) * 1000.0 / calc->z80.clockspeed;
		st->clock_at_bank = calc->z80.clock;
	}
	return st;
}

/* The core's clock ports read time(), renamed mcemu_time in the build. It answers with a fixed start
   plus the emulated time of the machine running on the thread, so a run does not depend on the
   host's clock or on how a test slices it. */
#define CLOCK_START 1700000000
static _Thread_local TilemCalc *running;

time_t mcemu_time(time_t *t)
{
	McState *st = running ? bank_time(running) : NULL;
	time_t now = CLOCK_START + (time_t)(st ? st->us / 1e6 : 0);

	if (t)
		*t = now;
	return now;
}

static void note_bank_write(TilemCalc *calc, dword port, byte value)
{
	McState *st;

	port &= 0xff;
	if (port >= 5 && port <= 7 && (st = state_of(calc)))
		st->banks[port - 5][value >> 3] |= 1 << (value & 7);
}

static void note_port_write(TilemCalc *calc, dword port, byte value)
{
	McState *st;

	port &= 0xff;
	if ((port == 1 || port == 3 || port == 4) && (st = state_of(calc)) && st->nports < PORT_LOG) {
		st->ports[st->nports].clock = calc->z80.clock;
		st->ports[st->nports].port = port;
		st->ports[st->nports++].value = value;
	}
}

static void note_lcd_access(TilemCalc *calc, dword port, byte value, int write)
{
	McState *st = state_of(calc);

	if (st && st->lcd_log && st->nlcd < LCD_LOG) {
		McLcdAccess *a = &st->lcd_log[st->nlcd++];

		a->clock = calc->z80.clock;
		a->port = port;
		a->value = value;
		a->write = write;
	}
}

static void out_aliased(TilemCalc *calc, dword port, byte value)
{
	dword before = lcd_busy_expiry(calc);

	if ((port & 0xff) == 0x20)
		bank_time(calc);
	note_bank_write(calc, port, value);
	note_port_write(calc, port, value);

	if (is_lcd_port(port) || (port & 0xff) == 0x20)
		note_lcd_access(calc, port, value, 1);
	xz_z80_out(calc, port, value);
	alias_spare_pages(calc);
	if (is_lcd_port(port))
		scale_lcd_busy(calc, before);
}

static byte in_scaled(TilemCalc *calc, dword port)
{
	dword before = lcd_busy_expiry(calc);
	byte value = xz_z80_in(calc, port);
	McState *st;

	if (is_lcd_port(port))
		scale_lcd_busy(calc, before);
	if ((port & 0xfd) == 0x10 && (st = state_of(calc)) && st->stuck)
		value |= 0x80;
	if (is_lcd_port(port))
		note_lcd_access(calc, port, value, 0);
	return value;
}

static void out_clocked(TilemCalc *calc, dword port, byte value)
{
	if ((port & 0xff) == 0x20)
		bank_time(calc);
	note_port_write(calc, port, value);
	xz_z80_out(calc, port, value);
	alias_spare_pages(calc);
}

typedef struct {
	uint16_t af, bc, de, hl, ix, iy, sp, pc, af2, bc2, de2, hl2;
	uint8_t i, iff1, iff2, im;
} McRegs;

TilemCalc *mcemu_new(const uint8_t *rom, size_t len)
{
	TilemCalc *calc = tilem_calc_new(TILEM_CALC_TI84P_SE);
	FILE *f = fmemopen((void *)rom, len, "rb");
	int ok = calc && f && tilem_calc_load_state(calc, f, NULL) == 0;
	int bp;

	if (f)
		fclose(f);
	if (!ok) {
		if (calc)
			tilem_calc_free(calc);
		return NULL;
	}
	tilem_calc_reset(calc);
	bp = tilem_z80_add_breakpoint(calc, TILEM_BREAK_MEM_EXEC, ENTRY, ENTRY, 0xffff, NULL, NULL);
	tilem_z80_run(calc, BOOT_LIMIT, NULL);
	tilem_z80_remove_breakpoint(calc, bp);
	if (calc->z80.r.pc.w.l != ENTRY) {
		tilem_calc_free(calc);
		return NULL;
	}
	claim_state(calc);
	calc->hw.z80_out = out_aliased;
	calc->hw.z80_in = in_scaled;
	alias_spare_pages(calc);
	calc->z80.emuflags |= TILEM_Z80_BREAK_EXCEPTIONS;
	tilem_z80_add_breakpoint(calc, TILEM_BREAK_EXECUTE, OP_HALT, OP_HALT, OP_MASK, halt_stops, NULL);
	return calc;
}

/* Makes the stub's gap routines fill what they open or free. `opened` and `closed` are the
   addresses of their last instructions; the words are the stub's own. A real OS image has none. */
void mcemu_fill_hooks(TilemCalc *calc, uint16_t opened, uint16_t closed, uint16_t heap_end,
		      uint16_t start, uint16_t len, uint8_t value)
{
	McState *st = state_of(calc);

	if (!st)
		abort();
	st->fill = (McFill){ heap_end, start, len, value };
	tilem_z80_add_breakpoint(calc, TILEM_BREAK_MEM_EXEC, opened, opened, 0xffff, fill_gap, NULL);
	tilem_z80_add_breakpoint(calc, TILEM_BREAK_MEM_EXEC, closed, closed, 0xffff, fill_freed, NULL);
}

/* A calculator that boots a real OS image from reset, with no stub entry and no HALT stop. An
   exception ends the run. */
TilemCalc *mcemu_new_os(const uint8_t *rom, size_t len)
{
	TilemCalc *calc = tilem_calc_new(TILEM_CALC_TI84P_SE);
	FILE *f = fmemopen((void *)rom, len, "rb");
	int ok = calc && f && tilem_calc_load_state(calc, f, NULL) == 0;

	if (f)
		fclose(f);
	if (!ok) {
		if (calc)
			tilem_calc_free(calc);
		return NULL;
	}
	tilem_calc_reset(calc);
	claim_state(calc);
	calc->hw.z80_out = out_clocked;
	alias_spare_pages(calc);
	calc->z80.emuflags |= TILEM_Z80_BREAK_EXCEPTIONS;
	return calc;
}

/* Runs on from the current state for the given emulated time; returns the stop reason. */
uint32_t mcemu_run_time(TilemCalc *calc, int microseconds)
{
	running = calc;
	bank_time(calc);
	mc_watch_run(calc, state_of(calc)->watch);
	return tilem_z80_run_time(calc, microseconds, NULL);
}

void mcemu_free(TilemCalc *calc)
{
	release_state(calc);
	tilem_calc_free(calc);
}
uint8_t *mcemu_mem(TilemCalc *calc) { return calc->mem; }
size_t mcemu_rom_size(const TilemCalc *calc) { return calc->hw.romsize; }
size_t mcemu_ram_size(const TilemCalc *calc) { return calc->hw.ramsize; }
uint32_t mcemu_ltop(TilemCalc *calc, uint32_t addr) { return calc->hw.mem_ltop(calc, addr); }
void mcemu_out(TilemCalc *calc, uint8_t port, uint8_t value)
{
	running = calc;
	calc->hw.z80_out(calc, port, value);
}

uint8_t mcemu_in(TilemCalc *calc, uint8_t port)
{
	running = calc;
	return calc->hw.z80_in(calc, port);
}

/* Where an interrupt in mode 1 and RST 38h go: 0038h, always on flash page 0. */
#define VECTOR_38 0x38

/* Runs until the instruction at one of two physical addresses is the next to execute, for at most
   `limit` T-states. Returns 1 when it is the first, 3 the second, 2 when the run reached 0038h
   first, 0 at the limit. The instruction the CPU stands on is not a stop: a run that starts on
   one of the addresses goes on and stops at it only when it comes round to it again. */
int mcemu_run_to_either(TilemCalc *calc, uint32_t first, uint32_t second, int limit)
{
	int type = TILEM_BREAK_MEM_EXEC | TILEM_BREAK_PHYSICAL;
	int a = tilem_z80_add_breakpoint(calc, type, first, first, 0xffffffff, NULL, NULL);
	int b = second == first ? -1 : tilem_z80_add_breakpoint(calc, type, second, second, 0xffffffff, NULL, NULL);
	int vector = tilem_z80_add_breakpoint(calc, type, VECTOR_38, VECTOR_38, 0xffffffff, NULL, NULL);
	uint32_t at;

	running = calc;
	bank_time(calc);
	mc_watch_run(calc, state_of(calc)->watch);
	tilem_z80_run(calc, limit, NULL);
	tilem_z80_remove_breakpoint(calc, a);
	if (b >= 0)
		tilem_z80_remove_breakpoint(calc, b);
	tilem_z80_remove_breakpoint(calc, vector);
	at = calc->hw.mem_ltop(calc, calc->z80.r.pc.w.l);
	return at == first ? 1 : at == second ? 3 : at == VECTOR_38 ? 2 : 0;
}

/* Runs until the instruction at a physical address is the next to execute, for at most `limit`
   T-states. Returns 1 when it is, 2 when the run reached 0038h first, 0 at the limit. A run
   that starts on the address goes on and stops at it only when it comes round to it again. */
int mcemu_run_to(TilemCalc *calc, uint32_t physical, int limit)
{
	return mcemu_run_to_either(calc, physical, physical, limit);
}

/* The CPU clock in T-states, which wraps at 32 bits. */
uint32_t mcemu_clock(const TilemCalc *calc) { return calc->z80.clock; }
int mcemu_khz(const TilemCalc *calc) { return calc->z80.clockspeed; }
/* Writes a port with the flash protection open, as the OS does for the protected ones. */
void mcemu_out_unlocked(TilemCalc *calc, uint8_t port, uint8_t value)
{
	byte was = calc->flash.unlock;

	running = calc;
	calc->flash.unlock = 1;
	calc->hw.z80_out(calc, port, value);
	calc->flash.unlock = was;
}

void mcemu_get_regs(const TilemCalc *calc, McRegs *out)
{
	const TilemZ80Regs *r = &calc->z80.r;

	out->af = r->af.w.l; out->bc = r->bc.w.l; out->de = r->de.w.l; out->hl = r->hl.w.l;
	out->ix = r->ix.w.l; out->iy = r->iy.w.l; out->sp = r->sp.w.l; out->pc = r->pc.w.l;
	out->af2 = r->af2.w.l; out->bc2 = r->bc2.w.l; out->de2 = r->de2.w.l; out->hl2 = r->hl2.w.l;
	out->i = r->ir.b.h; out->iff1 = r->iff1; out->iff2 = r->iff2; out->im = r->im;
}

void mcemu_set_regs(TilemCalc *calc, const McRegs *in)
{
	TilemZ80Regs *r = &calc->z80.r;

	r->af.w.l = in->af; r->bc.w.l = in->bc; r->de.w.l = in->de; r->hl.w.l = in->hl;
	r->ix.w.l = in->ix; r->iy.w.l = in->iy; r->sp.w.l = in->sp; r->pc.w.l = in->pc;
	r->af2.w.l = in->af2; r->bc2.w.l = in->bc2; r->de2.w.l = in->de2; r->hl2.w.l = in->hl2;
	r->ir.b.h = in->i; r->iff1 = in->iff1; r->iff2 = in->iff2; r->im = in->im;
	calc->z80.halted = 0;
}

void mcemu_key(TilemCalc *calc, int scancode, int down)
{
	if (down)
		tilem_keypad_press_key(calc, scancode);
	else
		tilem_keypad_release_key(calc, scancode);
}

/* Returns the stop reason; the T-states elapsed go to *elapsed. */
uint32_t mcemu_run(TilemCalc *calc, uint16_t pc, int limit, uint32_t *elapsed)
{
	uint32_t start;
	uint32_t reason;

	running = calc;
	bank_time(calc);
	memset(state_of(calc)->banks, 0, sizeof state_of(calc)->banks);
	calc->z80.r.iff1 = calc->z80.r.iff2 = 0;
	calc->z80.halted = 0;
	calc->z80.r.pc.d = pc;
	start = calc->z80.clock;
	mc_watch_run(calc, state_of(calc)->watch);
	reason = tilem_z80_run(calc, limit, NULL);
	*elapsed = calc->z80.clock - start;
	return reason;
}

uint16_t mcemu_pc(const TilemCalc *calc)
{
	return calc->z80.r.pc.w.l;
}

/* Runs on from the current state, interrupts as the program left them. */
uint32_t mcemu_resume(TilemCalc *calc, int limit, uint32_t *elapsed)
{
	uint32_t start = calc->z80.clock;
	uint32_t reason;

	running = calc;
	bank_time(calc);
	memset(state_of(calc)->banks, 0, sizeof state_of(calc)->banks);
	mc_watch_run(calc, state_of(calc)->watch);
	reason = tilem_z80_run(calc, limit, NULL);
	*elapsed = calc->z80.clock - start;
	return reason;
}

/* Copies the bit sets of values written to ports 5, 6 and 7 since this machine's last run or resume began. */
void mcemu_banks(TilemCalc *calc, uint8_t out[3][32]) { memcpy(out, state_of(calc)->banks, sizeof state_of(calc)->banks); }

/* Records every write the CPU makes into `len` logical addresses from `start`, changed value or not. */
void mcemu_watch(TilemCalc *calc, uint16_t start, uint32_t len) { mc_watch_arm(calc, &state_of(calc)->watch, start, len); }
void mcemu_unwatch(TilemCalc *calc) { mc_watch_disarm(calc, state_of(calc)->watch); }
int mcemu_watch_suspend(TilemCalc *calc) { return mc_watch_suspend(calc, state_of(calc)->watch); }
void mcemu_watch_resume(TilemCalc *calc) { mc_watch_resume(calc, state_of(calc)->watch); }
size_t mcemu_watch_len(TilemCalc *calc) { return mc_watch_len(state_of(calc)->watch); }
size_t mcemu_watch_take(TilemCalc *calc, McWrite *out, size_t cap, size_t *lost) { return mc_watch_take(state_of(calc)->watch, out, cap, lost); }

/* How many writes the record holds, and how many it has room for. */
size_t mcemu_port_len(TilemCalc *calc) { return state_of(calc)->nports; }
size_t mcemu_port_cap(void) { return PORT_LOG; }

/* Copies out the writes to ports 1, 3 and 4 since the last call and clears the record; the return is how many were recorded; a record that reaches PORT_LOG stopped taking writes. */
size_t mcemu_port_take(TilemCalc *calc, McPortWrite *out, size_t cap)
{
	McState *st = state_of(calc);
	size_t n = st->nports;

	memcpy(out, st->ports, (n < cap ? n : cap) * sizeof *out);
	st->nports = 0;
	return n;
}

/* Replaces the core's 50 clock LCD busy window, taken at 6 MHz, with `clocks`, or restores it with 0. */
void mcemu_set_lcd_busy_window(TilemCalc *calc, uint32_t clocks) { state_of(calc)->busy_window = clocks; }

/* Starts or stops recording the accesses to ports 10h to 13h and the writes to port 20h; either clears the record. */
void mcemu_lcd_trace(TilemCalc *calc, int on)
{
	McState *st = state_of(calc);

	free(st->lcd_log);
	st->lcd_log = on ? calloc(LCD_LOG, sizeof *st->lcd_log) : NULL;
	st->nlcd = 0;
}

size_t mcemu_lcd_trace_len(TilemCalc *calc) { return state_of(calc)->nlcd; }
size_t mcemu_lcd_trace_cap(void) { return LCD_LOG; }

/* Copies out the recorded accesses and clears the record; a record that reaches LCD_LOG stopped recording. */
size_t mcemu_lcd_trace_take(TilemCalc *calc, McLcdAccess *out, size_t cap)
{
	McState *st = state_of(calc);
	size_t n = st->nlcd;

	if (st->lcd_log)
		memcpy(out, st->lcd_log, (n < cap ? n : cap) * sizeof *out);
	st->nlcd = 0;
	return n;
}

/* Forces bit 7 of the LCD status port on, as a controller that never finishes would. */
void mcemu_stick_lcd_busy(TilemCalc *calc, int on) { state_of(calc)->stuck = on; }

/* One byte per pixel, 1 when lit; the core leaves the frame untouched while the LCD is off, so it starts zeroed. Returns 0 on success. */
int mcemu_lcd(TilemCalc *calc, uint8_t *out, int width, int height)
{
	TilemLCDBuffer *buf = tilem_lcd_buffer_new();
	int x, y, bad;

	tilem_lcd_get_frame1(calc, buf);
	bad = buf->width != width || buf->height != height;
	for (y = 0; !bad && y < height; y++)
		for (x = 0; x < width; x++)
			out[y * width + x] = buf->data[y * buf->rowstride + x] ? 1 : 0;
	tilem_lcd_buffer_free(buf);
	return bad;
}

/* The controller's memory as one byte per pixel, whatever the LCD-on flag and the halt state say; the row shift applies.
   get_lcd writes lcdwidth/8 bytes for each of lcdheight rows; a canary after them catches an overrun.
   Returns 0 on success, 1 when the size is not the core's, 2 when the core wrote past its rows. */
int mcemu_lcd_ram(TilemCalc *calc, uint8_t *out, int width, int height)
{
	int stride = calc->hw.lcdwidth / 8;
	size_t rows = (size_t)stride * calc->hw.lcdheight;
	uint8_t *bits;
	int x, y, i, overrun = 0;

	if (width != calc->hw.lcdwidth || height != calc->hw.lcdheight)
		return 1;
	bits = malloc(rows + SLACK);
	if (!bits)
		abort();
	memset(bits + rows, 0xA5, SLACK);
	calc->hw.get_lcd(calc, bits);
	for (i = 0; i < SLACK; i++)
		overrun |= bits[rows + i] != 0xA5;
	for (y = 0; !overrun && y < height; y++)
		for (x = 0; x < width; x++)
			out[y * width + x] = bits[y * stride + x / 8] >> (7 - x % 8) & 1;
	free(bits);
	return overrun ? 2 : 0;
}

/* A copy of a machine as it stood, and the harness's own record of it. */
typedef struct {
	TilemCalc *calc;
	double us;
	dword clock_at_bank;
	uint8_t banks[3][32];
	size_t nports;
	size_t nlcd;
	size_t nwatch;
} McSnap;

/* Copies the whole machine: memory, registers, timers, the hardware's registers, the LCD controller and the keypad. */
McSnap *mcemu_snapshot(TilemCalc *calc)
{
	McState *st = state_of(calc);
	McSnap *s = calloc(1, sizeof *s);

	if (!s || !st)
		abort();
	s->calc = tilem_calc_copy(calc);
	if (!s->calc)
		abort();
	s->us = st->us;
	s->clock_at_bank = st->clock_at_bank;
	memcpy(s->banks, st->banks, sizeof s->banks);
	s->nports = st->nports;
	s->nlcd = st->nlcd;
	s->nwatch = mc_watch_len(st->watch);
	return s;
}

/* Puts the machine back as the snapshot has it, in place: the pointer the harness knows it by stays. Port, LCD and watch records
   are cut back to their length then. */
void mcemu_restore(TilemCalc *calc, const McSnap *s)
{
	McState *st = state_of(calc);
	const TilemCalc *c = s->calc;
	dword msize = calc->hw.romsize + calc->hw.ramsize + calc->hw.lcdmemsize;
	byte *mem = calc->mem;
	dword *hwregs = calc->hwregs;
	TilemZ80Timer *timers = calc->z80.timers;
	TilemZ80Breakpoint *bps = calc->z80.breakpoints;

	if (!st || c->z80.ntimers != calc->z80.ntimers || c->hw.nhwregs != calc->hw.nhwregs)
		abort();
	memcpy(mem, c->mem, msize);
	memcpy(hwregs, c->hwregs, calc->hw.nhwregs * sizeof(dword));
	memcpy(timers, c->z80.timers, calc->z80.ntimers * sizeof(TilemZ80Timer));
	bps = realloc(bps, (c->z80.nbreakpoints ? c->z80.nbreakpoints : 1) * sizeof(TilemZ80Breakpoint));
	if (!bps)
		abort();
	memcpy(bps, c->z80.breakpoints, c->z80.nbreakpoints * sizeof(TilemZ80Breakpoint));
	memcpy(calc, c, sizeof *calc);
	calc->mem = mem;
	calc->ram = mem + calc->hw.romsize;
	calc->lcdmem = calc->ram + calc->hw.ramsize;
	calc->hwregs = hwregs;
	calc->z80.timers = timers;
	calc->z80.breakpoints = bps;
	st->us = s->us;
	st->clock_at_bank = s->clock_at_bank;
	memcpy(st->banks, s->banks, sizeof st->banks);
	if (st->nports > s->nports)
		st->nports = s->nports;
	if (st->nlcd > s->nlcd)
		st->nlcd = s->nlcd;
	mc_watch_truncate(st->watch, s->nwatch);
}

void mcemu_snapshot_free(McSnap *s)
{
	if (s) {
		tilem_calc_free(s->calc);
		free(s);
	}
}
