//! The editor's engine and the session's two AppVars in the built app: the engine on the kernel
//! page reading the library through its own stubs, with a workspace the test places, and the
//! routines that make, find and give back MCWORK and the log. The app is the one `make -C app`
//! builds, started on the stub OS; the ignored tests start it on the reference OS.

#[allow(dead_code)]
#[path = "app_pages/app.rs"]
mod app;
#[allow(dead_code)]
#[path = "app_pages/built.rs"]
mod built;
#[path = "try_session/count.rs"]
mod count;
#[path = "try_session/count_limit.rs"]
mod count_limit;
#[path = "try_session/delete_cost.rs"]
mod delete_cost;
#[path = "try_session/delete_no.rs"]
mod delete_no;
#[path = "try_session/delete_rig.rs"]
mod delete_rig;
#[path = "try_session/delete_steps.rs"]
mod delete_steps;
#[path = "try_session/delete_yes.rs"]
mod delete_yes;
#[path = "try_session/engine.rs"]
mod engine;
#[path = "try_session/estimate.rs"]
mod estimate;
#[allow(dead_code)]
#[path = "fm/fixture.rs"]
mod fixture;
#[path = "try_session/flash.rs"]
mod flash;
#[path = "try_session/leftover.rs"]
mod leftover;
#[path = "try_session/list.rs"]
mod list;
#[path = "try_session/list_cost.rs"]
mod list_cost;
#[path = "try_session/list_order.rs"]
mod list_order;
#[path = "try_session/list_rig.rs"]
mod list_rig;
#[allow(dead_code)]
#[path = "eg/mirror.rs"]
mod mirror;
#[path = "common/model_state.rs"]
mod model_state;
#[path = "try_session/myp_cost.rs"]
mod myp_cost;
#[path = "try_session/myp_del.rs"]
mod myp_del;
#[path = "try_session/myp_del_check.rs"]
mod myp_del_check;
#[path = "try_session/myp_del_cost.rs"]
mod myp_del_cost;
#[path = "try_session/myp_del_rig.rs"]
mod myp_del_rig;
#[path = "try_session/myp_ei.rs"]
mod myp_ei;
#[path = "try_session/myp_frames.rs"]
mod myp_frames;
#[path = "try_session/myp_open_cost.rs"]
mod myp_open_cost;
#[path = "try_session/myp_rig.rs"]
mod myp_rig;
#[path = "try_session/os_rig.rs"]
mod os_rig;
#[allow(dead_code)]
#[path = "common/page_labels.rs"]
mod page_labels;
#[path = "common/realos.rs"]
mod realos;
#[path = "common/regions.rs"]
mod regions;
#[path = "try_session/rig.rs"]
mod rig;
#[path = "try_session/scan.rs"]
mod scan;
#[path = "try_session/screen.rs"]
mod screen;
#[path = "try_session/stack_chain.rs"]
mod stack_chain;
#[path = "try_session/stack_entry.rs"]
mod stack_entry;
#[path = "try_session/stack_finish.rs"]
mod stack_finish;
#[path = "try_session/stack_marks.rs"]
mod stack_marks;
#[path = "try_session/stack_ring.rs"]
mod stack_ring;
#[path = "try_session/stack_table.rs"]
mod stack_table;
#[allow(dead_code)]
#[path = "eg/state.rs"]
mod state;
#[path = "try_session/step.rs"]
mod step;
#[allow(dead_code)]
#[path = "reader/support.rs"]
mod support;
#[allow(dead_code)]
#[path = "app_pages/table.rs"]
mod table;
#[allow(dead_code)]
#[path = "ui/support.rs"]
mod ui_support;
#[path = "try_session/vars.rs"]
mod vars;
#[path = "try_session/vars_os.rs"]
mod vars_os;
#[path = "try_session/vars_rig.rs"]
mod vars_rig;
