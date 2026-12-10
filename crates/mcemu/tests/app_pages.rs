//! The real metacalc.8xk, five code pages and a library, started through `launch` on the stub OS
//! and called from the entry page and from the draw page. Nothing stands in for a routine: the
//! pages are what `make -C app` builds, the frames are compared with the host model's canvas, and
//! the reader's answers with the library's own contents.

#[path = "app_pages/app.rs"]
mod app;
#[path = "app_pages/blit_cost.rs"]
mod blit_cost;
#[path = "app_pages/builds.rs"]
mod builds;
#[path = "app_pages/built.rs"]
mod built;
#[path = "app_pages/checking_chunks.rs"]
mod checking_chunks;
#[path = "app_pages/checking_cost.rs"]
mod checking_cost;
#[path = "app_pages/checking_depth.rs"]
mod checking_depth;
#[path = "app_pages/checking_entries.rs"]
mod checking_entries;
#[path = "app_pages/checking_entries_begin.rs"]
mod checking_entries_begin;
#[path = "app_pages/checking_entries_end.rs"]
mod checking_entries_end;
#[path = "app_pages/checking_entries_step.rs"]
mod checking_entries_step;
#[path = "app_pages/checking_errors.rs"]
mod checking_errors;
#[path = "app_pages/checking_exits.rs"]
mod checking_exits;
#[path = "app_pages/checking_first_status.rs"]
mod checking_first_status;
#[path = "app_pages/checking_flow.rs"]
mod checking_flow;
#[path = "app_pages/checking_forced.rs"]
mod checking_forced;
#[path = "app_pages/checking_frames.rs"]
mod checking_frames;
#[path = "app_pages/checking_headline.rs"]
mod checking_headline;
#[path = "app_pages/checking_idle.rs"]
mod checking_idle;
#[path = "app_pages/checking_keys.rs"]
mod checking_keys;
#[path = "app_pages/checking_leave.rs"]
mod checking_leave;
#[path = "app_pages/checking_play.rs"]
mod checking_play;
#[path = "app_pages/checking_real.rs"]
mod checking_real;
#[path = "app_pages/checking_real_cost.rs"]
mod checking_real_cost;
#[path = "app_pages/checking_real_exit.rs"]
mod checking_real_exit;
#[path = "app_pages/checking_real_forced.rs"]
mod checking_real_forced;
#[path = "app_pages/checking_returns.rs"]
mod checking_returns;
#[path = "app_pages/checking_rows.rs"]
mod checking_rows;
#[path = "app_pages/checking_stack.rs"]
mod checking_stack;
#[path = "app_pages/checking_whole.rs"]
mod checking_whole;
#[path = "app_pages/checkrig.rs"]
mod checkrig;
#[path = "app_pages/checkrig_wait.rs"]
mod checkrig_wait;
#[path = "app_pages/cost_stages.rs"]
mod cost_stages;
#[path = "app_pages/counts.rs"]
mod counts;
#[path = "app_pages/data.rs"]
mod data;
#[path = "app_pages/dist_boundary.rs"]
mod dist_boundary;
#[path = "app_pages/dist_corrupt.rs"]
mod dist_corrupt;
#[path = "app_pages/dist_depth.rs"]
mod dist_depth;
#[path = "app_pages/dist_depth_long.rs"]
mod dist_depth_long;
#[path = "app_pages/dist_edge.rs"]
mod dist_edge;
#[path = "app_pages/dist_errors.rs"]
mod dist_errors;
#[path = "app_pages/dist_every_key.rs"]
mod dist_every_key;
#[path = "app_pages/dist_far.rs"]
mod dist_far;
#[path = "app_pages/dist_forced.rs"]
mod dist_forced;
#[path = "app_pages/dist_forced_scroll.rs"]
mod dist_forced_scroll;
#[path = "app_pages/dist_frames.rs"]
mod dist_frames;
#[path = "app_pages/dist_handler.rs"]
mod dist_handler;
#[path = "app_pages/dist_keys.rs"]
mod dist_keys;
#[path = "app_pages/dist_large.rs"]
mod dist_large;
#[allow(dead_code)]
#[path = "app_pages/dist_lib.rs"]
mod dist_lib;
#[path = "app_pages/dist_long.rs"]
mod dist_long;
#[path = "app_pages/dist_more.rs"]
mod dist_more;
#[path = "app_pages/dist_past.rs"]
mod dist_past;
#[path = "app_pages/dist_power.rs"]
mod dist_power;
#[path = "app_pages/dist_real.rs"]
mod dist_real;
#[path = "app_pages/dist_real_scroll.rs"]
mod dist_real_scroll;
#[path = "app_pages/dist_real_split.rs"]
mod dist_real_split;
#[path = "app_pages/dist_refuse.rs"]
mod dist_refuse;
#[path = "app_pages/dist_refuse_scroll.rs"]
mod dist_refuse_scroll;
#[path = "app_pages/dist_rig.rs"]
mod dist_rig;
#[path = "app_pages/dist_rows.rs"]
mod dist_rows;
#[path = "app_pages/dist_screens.rs"]
mod dist_screens;
#[path = "app_pages/dist_shapes.rs"]
mod dist_shapes;
#[path = "app_pages/dist_ship.rs"]
mod dist_ship;
#[path = "app_pages/dist_straddle.rs"]
mod dist_straddle;
#[path = "app_pages/dist_straddle_rows.rs"]
mod dist_straddle_rows;
#[path = "app_pages/dist_stray.rs"]
mod dist_stray;
#[path = "app_pages/dist_table.rs"]
mod dist_table;
#[path = "app_pages/dist_then.rs"]
mod dist_then;
#[path = "app_pages/dist_watch.rs"]
mod dist_watch;
#[path = "app_pages/draw.rs"]
mod draw;
#[allow(dead_code)]
#[path = "try_session/rig.rs"]
mod eg_caller;
#[path = "common/exit_kit.rs"]
mod exit_kit;
#[allow(dead_code)]
#[path = "fm/fixture.rs"]
mod fixture;
#[path = "app_pages/frame_counts.rs"]
mod frame_counts;
#[path = "app_pages/frame_equiv.rs"]
mod frame_equiv;
#[path = "app_pages/frame_mask.rs"]
mod frame_mask;
#[path = "app_pages/frame_rig.rs"]
mod frame_rig;
#[allow(dead_code)]
#[path = "common/guard.rs"]
mod guard;
#[path = "app_pages/handled.rs"]
mod handled;
#[path = "app_pages/idle.rs"]
mod idle;
#[path = "app_pages/idle_appon.rs"]
mod idle_appon;
#[path = "app_pages/idle_bounce.rs"]
mod idle_bounce;
#[path = "app_pages/idle_held.rs"]
mod idle_held;
#[path = "app_pages/idle_keys.rs"]
mod idle_keys;
#[path = "app_pages/idle_launch.rs"]
mod idle_launch;
#[path = "app_pages/idle_loop.rs"]
mod idle_loop;
#[path = "app_pages/idle_on.rs"]
mod idle_on;
#[path = "app_pages/idle_onend.rs"]
mod idle_onend;
#[path = "app_pages/idle_onkey.rs"]
mod idle_onkey;
#[path = "app_pages/idle_power.rs"]
mod idle_power;
#[path = "app_pages/idle_repeat.rs"]
mod idle_repeat;
#[path = "app_pages/idle_results.rs"]
mod idle_results;
#[path = "app_pages/idlerig.rs"]
mod idlerig;
#[path = "app_pages/idlerig_script.rs"]
mod idlerig_script;
#[path = "app_pages/idlerig_watch.rs"]
mod idlerig_watch;
#[path = "app_pages/key_memory.rs"]
mod key_memory;
#[path = "app_pages/key_scans.rs"]
mod key_scans;
#[path = "app_pages/keys.rs"]
mod keys;
#[path = "app_pages/keys_walk.rs"]
mod keys_walk;
#[path = "app_pages/list_cost.rs"]
mod list_cost;
#[path = "app_pages/list_depth.rs"]
mod list_depth;
#[path = "app_pages/list_exits.rs"]
mod list_exits;
#[path = "app_pages/list_fail.rs"]
mod list_fail;
#[path = "app_pages/list_find_arms.rs"]
mod list_find_arms;
#[path = "app_pages/list_find_cost.rs"]
mod list_find_cost;
#[path = "app_pages/list_find_depth.rs"]
mod list_find_depth;
#[path = "app_pages/list_find_double.rs"]
mod list_find_double;
#[path = "app_pages/list_find_every.rs"]
mod list_find_every;
#[path = "app_pages/list_find_exits.rs"]
mod list_find_exits;
#[path = "app_pages/list_find_far.rs"]
mod list_find_far;
#[path = "app_pages/list_find_frames.rs"]
mod list_find_frames;
#[path = "app_pages/list_find_keys.rs"]
mod list_find_keys;
#[path = "app_pages/list_find_lost.rs"]
mod list_find_lost;
#[path = "app_pages/list_find_real.rs"]
mod list_find_real;
#[path = "app_pages/list_find_rig.rs"]
mod list_find_rig;
#[path = "app_pages/list_find_rom.rs"]
mod list_find_rom;
#[path = "app_pages/list_find_runs.rs"]
mod list_find_runs;
#[path = "app_pages/list_find_sections.rs"]
mod list_find_sections;
#[path = "app_pages/list_find_start.rs"]
mod list_find_start;
#[path = "app_pages/list_find_title.rs"]
mod list_find_title;
#[path = "app_pages/list_find_wait.rs"]
mod list_find_wait;
#[path = "app_pages/list_find_walk.rs"]
mod list_find_walk;
#[path = "app_pages/list_frames.rs"]
mod list_frames;
#[path = "app_pages/list_keys.rs"]
mod list_keys;
#[path = "app_pages/list_kind_depth.rs"]
mod list_kind_depth;
#[path = "app_pages/list_kind_edges.rs"]
mod list_kind_edges;
#[path = "app_pages/list_kind_f3.rs"]
mod list_kind_f3;
#[path = "app_pages/list_kind_far.rs"]
mod list_kind_far;
#[path = "app_pages/list_kind_frames.rs"]
mod list_kind_frames;
#[path = "app_pages/list_kind_keys.rs"]
mod list_kind_keys;
#[path = "app_pages/list_kind_lost.rs"]
mod list_kind_lost;
#[path = "app_pages/list_kind_open.rs"]
mod list_kind_open;
#[path = "app_pages/list_kind_real.rs"]
mod list_kind_real;
#[path = "app_pages/list_kind_rig.rs"]
mod list_kind_rig;
#[path = "app_pages/list_kind_rom.rs"]
mod list_kind_rom;
#[path = "app_pages/list_kind_stays.rs"]
mod list_kind_stays;
#[path = "app_pages/list_open.rs"]
mod list_open;
#[path = "app_pages/list_power.rs"]
mod list_power;
#[path = "app_pages/list_preview.rs"]
mod list_preview;
#[path = "app_pages/list_real.rs"]
mod list_real;
#[path = "app_pages/list_real_cost.rs"]
mod list_real_cost;
#[path = "app_pages/list_rig.rs"]
mod list_rig;
#[path = "app_pages/list_wait.rs"]
mod list_wait;
#[path = "app_pages/myp_count.rs"]
mod myp_count;
#[path = "app_pages/myp_cursor.rs"]
mod myp_cursor;
#[path = "app_pages/myp_del_keys.rs"]
mod myp_del_keys;
#[path = "app_pages/myp_del_shell.rs"]
mod myp_del_shell;
#[path = "app_pages/myp_del_watch.rs"]
mod myp_del_watch;
#[path = "app_pages/myp_finish.rs"]
mod myp_finish;
#[path = "app_pages/myp_leave.rs"]
mod myp_leave;
#[path = "app_pages/myp_open.rs"]
mod myp_open;
#[path = "app_pages/myp_open_cost.rs"]
mod myp_open_cost;
#[path = "app_pages/myp_open_more.rs"]
mod myp_open_more;
#[path = "app_pages/myp_open_ram.rs"]
mod myp_open_ram;
#[path = "app_pages/myp_open_return.rs"]
mod myp_open_return;
#[path = "app_pages/myp_open_whole.rs"]
mod myp_open_whole;
#[path = "app_pages/myp_power.rs"]
mod myp_power;
#[path = "app_pages/myp_refused.rs"]
mod myp_refused;
#[path = "app_pages/myp_shots.rs"]
mod myp_shots;
#[path = "app_pages/myp_shots_rig.rs"]
mod myp_shots_rig;
#[path = "app_pages/myp_snap.rs"]
mod myp_snap;
#[path = "app_pages/numbers.rs"]
mod numbers;
#[path = "common/refs.rs"]
mod oracle;
#[path = "common/osvars.rs"]
mod osvars;
#[path = "common/page_labels.rs"]
mod page_labels;
#[path = "app_pages/patch_cost.rs"]
mod patch_cost;
#[path = "app_pages/patch_flag.rs"]
mod patch_flag;
#[path = "app_pages/power.rs"]
mod power;
#[path = "app_pages/profile.rs"]
mod profile;
#[path = "app_pages/proof_busy.rs"]
mod proof_busy;
#[path = "app_pages/proof_calls.rs"]
mod proof_calls;
#[path = "app_pages/proof_caps.rs"]
mod proof_caps;
#[path = "app_pages/proof_cost_lib.rs"]
mod proof_cost_lib;
#[path = "app_pages/proof_cost_meter.rs"]
mod proof_cost_meter;
#[path = "app_pages/proof_cost_parts.rs"]
mod proof_cost_parts;
#[path = "app_pages/proof_cost_rom.rs"]
mod proof_cost_rom;
#[path = "app_pages/proof_depth.rs"]
mod proof_depth;
#[path = "app_pages/proof_ellipsis.rs"]
mod proof_ellipsis;
#[path = "app_pages/proof_gen.rs"]
mod proof_gen;
#[path = "app_pages/proof_libs.rs"]
mod proof_libs;
#[path = "app_pages/proof_marks.rs"]
mod proof_marks;
#[path = "app_pages/proof_notices.rs"]
mod proof_notices;
#[path = "app_pages/proof_off.rs"]
mod proof_off;
#[path = "app_pages/proof_order.rs"]
mod proof_order;
#[path = "app_pages/proof_partial.rs"]
mod proof_partial;
#[path = "app_pages/proof_paths.rs"]
mod proof_paths;
#[path = "app_pages/proof_pins.rs"]
mod proof_pins;
#[path = "app_pages/proof_refresh.rs"]
mod proof_refresh;
#[path = "app_pages/proof_refusals.rs"]
mod proof_refusals;
#[path = "app_pages/proof_rig.rs"]
mod proof_rig;
#[path = "app_pages/proof_shell_walk.rs"]
mod proof_shell_walk;
#[path = "app_pages/proof_slow.rs"]
mod proof_slow;
#[path = "app_pages/proof_smoke.rs"]
mod proof_smoke;
#[path = "app_pages/proof_states.rs"]
mod proof_states;
#[path = "app_pages/proof_tall.rs"]
mod proof_tall;
#[path = "app_pages/proof_tc.rs"]
mod proof_tc;
#[path = "app_pages/proof_view.rs"]
mod proof_view;
#[path = "app_pages/proof_view_rom.rs"]
mod proof_view_rom;
#[path = "app_pages/proof_walk.rs"]
mod proof_walk;
#[path = "app_pages/proof_watch.rs"]
mod proof_watch;
#[path = "app_pages/proof_widths.rs"]
mod proof_widths;
#[allow(dead_code)]
#[path = "common/proofs.rs"]
mod proofs;
#[path = "app_pages/pw_goal_rom.rs"]
mod pw_goal_rom;
#[path = "app_pages/pw_rom.rs"]
mod pw_rom;
#[path = "app_pages/real.rs"]
mod real;
#[path = "common/realos.rs"]
mod realos;
#[path = "common/regions.rs"]
mod regions;
#[path = "app_pages/rig_block.rs"]
mod rig_block;
#[path = "app_pages/rig_guards.rs"]
mod rig_guards;
#[path = "app_pages/rig_ram.rs"]
mod rig_ram;
#[path = "app_pages/rig_rest.rs"]
mod rig_rest;
#[path = "app_pages/room.rs"]
mod room;
#[path = "app_pages/screen.rs"]
mod screen;
#[path = "app_pages/screens.rs"]
mod screens;
#[path = "app_pages/sections_big.rs"]
mod sections_big;
#[path = "app_pages/sections_depth.rs"]
mod sections_depth;
#[path = "app_pages/sections_enter_store.rs"]
mod sections_enter_store;
#[path = "app_pages/sections_every_key.rs"]
mod sections_every_key;
#[path = "app_pages/sections_fail.rs"]
mod sections_fail;
#[path = "app_pages/sections_frames.rs"]
mod sections_frames;
#[path = "app_pages/sections_jump.rs"]
mod sections_jump;
#[path = "app_pages/sections_land.rs"]
mod sections_land;
#[path = "app_pages/sections_land_paths.rs"]
mod sections_land_paths;
#[path = "app_pages/sections_lcd_trace.rs"]
mod sections_lcd_trace;
#[path = "app_pages/sections_owner.rs"]
mod sections_owner;
#[path = "app_pages/sections_partial.rs"]
mod sections_partial;
#[path = "app_pages/sections_partial_cost.rs"]
mod sections_partial_cost;
#[path = "app_pages/sections_power.rs"]
mod sections_power;
#[path = "app_pages/sections_push_fail.rs"]
mod sections_push_fail;
#[path = "app_pages/sections_real_cost.rs"]
mod sections_real_cost;
#[path = "app_pages/sections_rig.rs"]
mod sections_rig;
#[path = "app_pages/sections_ring_walk.rs"]
mod sections_ring_walk;
#[path = "app_pages/sections_scroll_cases.rs"]
mod sections_scroll_cases;
#[path = "app_pages/sections_titlebar.rs"]
mod sections_titlebar;
#[path = "app_pages/sections_walk.rs"]
mod sections_walk;
#[path = "app_pages/sections_watch.rs"]
mod sections_watch;
#[path = "app_pages/sections_watch_case.rs"]
mod sections_watch_case;
#[path = "app_pages/sections_window.rs"]
mod sections_window;
#[path = "app_pages/sentinel.rs"]
mod sentinel;
#[path = "app_pages/shell_cost.rs"]
mod shell_cost;
#[path = "app_pages/shell_rest.rs"]
mod shell_rest;
#[path = "app_pages/shellrig.rs"]
mod shellrig;
#[path = "app_pages/speed.rs"]
mod speed;
#[path = "app_pages/stack_margin.rs"]
mod stack_margin;
#[path = "app_pages/stage.rs"]
mod stage;
#[path = "app_pages/store_pages.rs"]
mod store_pages;
#[path = "app_pages/store_rule.rs"]
mod store_rule;
#[path = "app_pages/stubs.rs"]
mod stubs;
#[path = "app_pages/stubs_bodies.rs"]
mod stubs_bodies;
#[path = "app_pages/stubs_eg.rs"]
mod stubs_eg;
#[path = "app_pages/stubs_eg_run.rs"]
mod stubs_eg_run;
#[path = "app_pages/stubs_job.rs"]
mod stubs_job;
#[path = "app_pages/stubs_scan.rs"]
mod stubs_scan;
#[path = "app_pages/sweep_rig.rs"]
mod sweep_rig;
#[path = "app_pages/table.rs"]
mod table;
#[path = "app_pages/table_watch.rs"]
mod table_watch;
#[path = "app_pages/table_watch_plants.rs"]
mod table_watch_plants;
#[path = "app_pages/table_watch_real.rs"]
mod table_watch_real;
#[path = "app_pages/theorem_caps.rs"]
mod theorem_caps;
#[path = "app_pages/theorem_cases.rs"]
mod theorem_cases;
#[path = "app_pages/theorem_depth.rs"]
mod theorem_depth;
#[path = "app_pages/theorem_errors.rs"]
mod theorem_errors;
#[path = "app_pages/theorem_every.rs"]
mod theorem_every;
#[path = "app_pages/theorem_floors.rs"]
mod theorem_floors;
#[path = "app_pages/theorem_frames.rs"]
mod theorem_frames;
#[path = "app_pages/theorem_gap.rs"]
mod theorem_gap;
#[path = "app_pages/theorem_idle.rs"]
mod theorem_idle;
#[path = "app_pages/theorem_keys.rs"]
mod theorem_keys;
#[path = "app_pages/theorem_mirror.rs"]
mod theorem_mirror;
#[path = "app_pages/theorem_nest.rs"]
mod theorem_nest;
#[path = "app_pages/theorem_part_cost.rs"]
mod theorem_part_cost;
#[path = "app_pages/theorem_parts.rs"]
mod theorem_parts;
#[path = "app_pages/theorem_paths.rs"]
mod theorem_paths;
#[path = "app_pages/theorem_probe.rs"]
mod theorem_probe;
#[path = "app_pages/theorem_real.rs"]
mod theorem_real;
#[path = "app_pages/theorem_refuse.rs"]
mod theorem_refuse;
#[path = "app_pages/theorem_return.rs"]
mod theorem_return;
#[path = "app_pages/theorem_rig.rs"]
mod theorem_rig;
#[path = "app_pages/theorem_shell_real.rs"]
mod theorem_shell_real;
#[path = "app_pages/theorem_slow.rs"]
mod theorem_slow;
#[path = "app_pages/theorem_stay.rs"]
mod theorem_stay;
#[path = "app_pages/theorem_straddle.rs"]
mod theorem_straddle;
#[path = "app_pages/theorem_stray.rs"]
mod theorem_stray;
#[path = "app_pages/theorem_then.rs"]
mod theorem_then;
#[path = "app_pages/theorem_title.rs"]
mod theorem_title;
#[path = "app_pages/theorem_watch.rs"]
mod theorem_watch;
#[path = "app_pages/tick.rs"]
mod tick;
#[path = "app_pages/timer_spacing.rs"]
mod timer_spacing;
#[path = "app_pages/tree_arrows.rs"]
mod tree_arrows;
#[path = "app_pages/tree_keys.rs"]
mod tree_keys;
#[path = "app_pages/tree_on.rs"]
mod tree_on;
#[path = "app_pages/tree_quit.rs"]
mod tree_quit;
#[path = "app_pages/tree_relaunch.rs"]
mod tree_relaunch;
#[path = "app_pages/tree_rig.rs"]
mod tree_rig;
#[path = "app_pages/tree_sweep.rs"]
mod tree_sweep;
#[path = "app_pages/tree_sweep_ship.rs"]
mod tree_sweep_ship;
#[path = "app_pages/tree_wake.rs"]
mod tree_wake;
#[path = "app_pages/tree_wake_check.rs"]
mod tree_wake_check;
#[path = "app_pages/try_aply.rs"]
mod try_aply;
#[path = "app_pages/try_aply_cost.rs"]
mod try_aply_cost;
#[path = "app_pages/try_budget.rs"]
mod try_budget;
#[path = "app_pages/try_cands.rs"]
mod try_cands;
#[path = "app_pages/try_cap.rs"]
mod try_cap;
#[path = "app_pages/try_cursor.rs"]
mod try_cursor;
#[path = "app_pages/try_cursor_cost.rs"]
mod try_cursor_cost;
#[path = "app_pages/try_direct.rs"]
mod try_direct;
#[path = "app_pages/try_exact.rs"]
mod try_exact;
#[path = "app_pages/try_export.rs"]
mod try_export;
#[path = "app_pages/try_finish.rs"]
mod try_finish;
#[path = "app_pages/try_finish_cost.rs"]
mod try_finish_cost;
#[path = "app_pages/try_goal_cost.rs"]
mod try_goal_cost;
#[path = "app_pages/try_goals.rs"]
mod try_goals;
#[path = "app_pages/try_high.rs"]
mod try_high;
#[path = "app_pages/try_interrupt.rs"]
mod try_interrupt;
#[path = "app_pages/try_interrupt_big.rs"]
mod try_interrupt_big;
#[path = "app_pages/try_interrupt_keys.rs"]
mod try_interrupt_keys;
#[path = "app_pages/try_interrupt_watch.rs"]
mod try_interrupt_watch;
#[path = "app_pages/try_key_cost.rs"]
mod try_key_cost;
#[path = "app_pages/try_keys_pending.rs"]
mod try_keys_pending;
#[path = "app_pages/try_limits.rs"]
mod try_limits;
#[path = "app_pages/try_mark.rs"]
mod try_mark;
#[path = "app_pages/try_marked.rs"]
mod try_marked;
#[path = "app_pages/try_marks_kept.rs"]
mod try_marks_kept;
#[path = "app_pages/try_marks_rig.rs"]
mod try_marks_rig;
#[path = "app_pages/try_marks_steps.rs"]
mod try_marks_steps;
#[path = "app_pages/try_marks_table.rs"]
mod try_marks_table;
#[path = "app_pages/try_moves.rs"]
mod try_moves;
#[path = "app_pages/try_notices.rs"]
mod try_notices;
#[path = "app_pages/try_open.rs"]
mod try_open;
#[path = "app_pages/try_open_goal.rs"]
mod try_open_goal;
#[path = "app_pages/try_over32.rs"]
mod try_over32;
#[path = "app_pages/try_part.rs"]
mod try_part;
#[path = "app_pages/try_part_cost.rs"]
mod try_part_cost;
#[path = "app_pages/try_part_frames.rs"]
mod try_part_frames;
#[path = "app_pages/try_pending.rs"]
mod try_pending;
#[path = "app_pages/try_poll.rs"]
mod try_poll;
#[path = "app_pages/try_prefixes.rs"]
mod try_prefixes;
#[path = "app_pages/try_proofs.rs"]
mod try_proofs;
#[path = "app_pages/try_proofs_run.rs"]
mod try_proofs_run;
#[path = "app_pages/try_proofs_ship.rs"]
mod try_proofs_ship;
#[path = "app_pages/try_refuse.rs"]
mod try_refuse;
#[path = "app_pages/try_refuse_len.rs"]
mod try_refuse_len;
#[path = "app_pages/try_refused.rs"]
mod try_refused;
#[path = "app_pages/try_ring_cost.rs"]
mod try_ring_cost;
#[path = "app_pages/try_sample.rs"]
mod try_sample;
#[path = "app_pages/try_scan_cost.rs"]
mod try_scan_cost;
#[path = "app_pages/try_screen.rs"]
mod try_screen;
#[path = "app_pages/try_shape_room.rs"]
mod try_shape_room;
#[path = "app_pages/try_slow.rs"]
mod try_slow;
#[path = "app_pages/try_slow_power.rs"]
mod try_slow_power;
#[path = "app_pages/try_sweeps.rs"]
mod try_sweeps;
#[path = "app_pages/try_sweeps_ship.rs"]
mod try_sweeps_ship;
#[path = "app_pages/try_tree.rs"]
mod try_tree;
#[path = "app_pages/try_tree_cost.rs"]
mod try_tree_cost;
#[path = "app_pages/try_tree_go.rs"]
mod try_tree_go;
#[path = "app_pages/try_tree_move_cost.rs"]
mod try_tree_move_cost;
#[path = "app_pages/try_unchecked_cost.rs"]
mod try_unchecked_cost;
#[path = "app_pages/try_undo_bad.rs"]
mod try_undo_bad;
#[path = "app_pages/try_use.rs"]
mod try_use;
#[path = "app_pages/try_verdict.rs"]
mod try_verdict;
#[path = "app_pages/try_views.rs"]
mod try_views;
#[path = "app_pages/try_wake.rs"]
mod try_wake;
#[path = "app_pages/try_watch.rs"]
mod try_watch;
#[path = "app_pages/try_zoom.rs"]
mod try_zoom;
#[path = "app_pages/wide_cost.rs"]
mod wide_cost;

#[allow(dead_code)]
#[path = "fm/rig.rs"]
mod rig;
#[allow(dead_code)]
#[path = "reader/support.rs"]
mod support;
#[allow(dead_code)]
#[path = "ui/support.rs"]
mod ui_support;
