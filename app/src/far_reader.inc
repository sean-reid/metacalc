; The reader's public routines, and the proof walk's, as the draw page calls them. The entry page
; includes this file for the stubs. The draw page includes it for the stubs of the nine routines fm
; calls, which come first and stand at the same addresses on both pages, and stops there: far_table_end
; is where they end. Around the code that calls the reader it includes it again with FAR_ALIASES
; defined, so that `call lib_glyphs` reaches far_lib_glyphs, and with FAR_UNALIASES after it. FAR_CUT
; points the alias of every other name at a name defined nowhere, so that a call to one on the draw
; page stops the assembly. A name here is listed in each section, except lib_typecodes, which only the engine calls
; through its stub on the kernel page: it has no entry here and a line in FAR_CUT and in FAR_UNALIASES only.
#ifdef FAR_STUBS
FAR_DATA_ENTRY(lib_read, far_lib_read)
FAR_DATA_ENTRY(lib_symbol_counts, far_lib_symbol_counts)
FAR_DATA_ENTRY(lib_conclusion, far_lib_conclusion)
FAR_DATA_ENTRY(lib_hypothesis, far_lib_hypothesis)
FAR_DATA_ENTRY(lib_glyphs, far_lib_glyphs)
FAR_DATA_ENTRY(lib_syntax_count, far_lib_syntax_count)
FAR_DATA_ENTRY(lib_tree, far_lib_tree)
FAR_DATA_ENTRY(lib_arities, far_lib_arities)
FAR_DATA_ENTRY(lib_shapes, far_lib_shapes)
#ifndef FAR_ON_DRAW
far_table_end .equ $
FAR_DATA_ENTRY(lib_open, far_lib_open)
FAR_DATA_ENTRY(lib_assertion_count, far_lib_assertion_count)
FAR_DATA_ENTRY(lib_symbol_name, far_lib_symbol_name)
FAR_DATA_ENTRY(lib_label, far_lib_label)
FAR_DATA_ENTRY(lib_record, far_lib_record)
FAR_DATA_ENTRY(lib_sections, far_lib_sections)
FAR_DATA_ENTRY(lib_title_count, far_lib_title_count)
FAR_DATA_ENTRY(lib_title, far_lib_title)
FAR_DATA_ENTRY(lib_title_for, far_lib_title_for)
FAR_DATA_ENTRY(lib_glyph_map, far_lib_glyph_map)
FAR_DATA_ENTRY(lib_glyph, far_lib_glyph)
FAR_DATA_ENTRY(lib_syntax, far_lib_syntax)
FAR_DATA_ENTRY(lib_shape, far_lib_shape)
FAR_DATA_ENTRY(lib_kind_next, far_lib_kind_next)
FAR_DATA_ENTRY(lib_kind_prev, far_lib_kind_prev)
FAR_DATA_ENTRY(lib_find_range, far_lib_find_range)
FAR_DATA_ENTRY(lib_find_walk, far_lib_find_walk)
FAR_DATA_ENTRY(lib_find_copy, far_lib_find_copy)
FAR_DATA_ENTRY(lib_proof, far_lib_proof)
FAR_DATA_ENTRY(lib_scan, far_lib_scan)
FAR_DATA_ENTRY(lib_pack, far_lib_pack)
FAR_DATA_ENTRY(pw_shape, far_pw_shape)
FAR_DATA_ENTRY(pw_more, far_pw_more)
FAR_DATA_ENTRY(pw_find, far_pw_find)
FAR_DATA_ENTRY(pw_goal, far_pw_goal)
FAR_DATA_ENTRY(pw_goal_more, far_pw_goal_more)
#endif
#endif
#ifdef FAR_ALIASES
#define lib_read far_lib_read
#define lib_symbol_counts far_lib_symbol_counts
#define lib_conclusion far_lib_conclusion
#define lib_hypothesis far_lib_hypothesis
#define lib_glyphs far_lib_glyphs
#define lib_syntax_count far_lib_syntax_count
#define lib_tree far_lib_tree
#define lib_arities far_lib_arities
#define lib_shapes far_lib_shapes
#define lib_open far_lib_open
#define lib_assertion_count far_lib_assertion_count
#define lib_symbol_name far_lib_symbol_name
#define lib_label far_lib_label
#define lib_record far_lib_record
#define lib_sections far_lib_sections
#define lib_title_count far_lib_title_count
#define lib_title far_lib_title
#define lib_title_for far_lib_title_for
#define lib_glyph_map far_lib_glyph_map
#define lib_glyph far_lib_glyph
#define lib_syntax far_lib_syntax
#define lib_shape far_lib_shape
#define lib_kind_next far_lib_kind_next
#define lib_kind_prev far_lib_kind_prev
#define lib_find_range far_lib_find_range
#define lib_find_walk far_lib_find_walk
#define lib_find_copy far_lib_find_copy
#define lib_proof far_lib_proof
#define lib_scan far_lib_scan
#define lib_pack far_lib_pack
#define pw_shape far_pw_shape
#define pw_more far_pw_more
#define pw_find far_pw_find
#define pw_goal far_pw_goal
#define pw_goal_more far_pw_goal_more
#endif
#ifdef FAR_UNALIASES
#undef lib_read
#undef lib_symbol_counts
#undef lib_conclusion
#undef lib_hypothesis
#undef lib_glyphs
#undef lib_syntax_count
#undef lib_tree
#undef lib_arities
#undef lib_shapes
#undef lib_open
#undef lib_assertion_count
#undef lib_symbol_name
#undef lib_label
#undef lib_record
#undef lib_sections
#undef lib_title_count
#undef lib_title
#undef lib_title_for
#undef lib_glyph_map
#undef lib_glyph
#undef lib_syntax
#undef lib_shape
#undef lib_kind_next
#undef lib_kind_prev
#undef lib_find_range
#undef lib_find_walk
#undef lib_find_copy
#undef lib_proof
#undef lib_scan
#undef lib_pack
#undef pw_shape
#undef pw_more
#undef pw_find
#undef pw_goal
#undef pw_goal_more
#undef lib_typecodes
#endif
#ifdef FAR_CUT
#define lib_typecodes no_far_entry_for_lib_typecodes_on_the_draw_page
#undef lib_open
#define lib_open no_far_entry_for_lib_open_on_the_draw_page
#undef lib_assertion_count
#define lib_assertion_count no_far_entry_for_lib_assertion_count_on_the_draw_page
#undef lib_symbol_name
#define lib_symbol_name no_far_entry_for_lib_symbol_name_on_the_draw_page
#undef lib_label
#define lib_label no_far_entry_for_lib_label_on_the_draw_page
#undef lib_record
#define lib_record no_far_entry_for_lib_record_on_the_draw_page
#undef lib_sections
#define lib_sections no_far_entry_for_lib_sections_on_the_draw_page
#undef lib_title_count
#define lib_title_count no_far_entry_for_lib_title_count_on_the_draw_page
#undef lib_title
#define lib_title no_far_entry_for_lib_title_on_the_draw_page
#undef lib_title_for
#define lib_title_for no_far_entry_for_lib_title_for_on_the_draw_page
#undef lib_glyph_map
#define lib_glyph_map no_far_entry_for_lib_glyph_map_on_the_draw_page
#undef lib_glyph
#define lib_glyph no_far_entry_for_lib_glyph_on_the_draw_page
#undef lib_syntax
#define lib_syntax no_far_entry_for_lib_syntax_on_the_draw_page
#undef lib_shape
#define lib_shape no_far_entry_for_lib_shape_on_the_draw_page
#undef lib_kind_next
#define lib_kind_next no_far_entry_for_lib_kind_next_on_the_draw_page
#undef lib_kind_prev
#define lib_kind_prev no_far_entry_for_lib_kind_prev_on_the_draw_page
#undef lib_find_range
#define lib_find_range no_far_entry_for_lib_find_range_on_the_draw_page
#undef lib_find_walk
#define lib_find_walk no_far_entry_for_lib_find_walk_on_the_draw_page
#undef lib_find_copy
#define lib_find_copy no_far_entry_for_lib_find_copy_on_the_draw_page
#undef lib_proof
#define lib_proof no_far_entry_for_lib_proof_on_the_draw_page
#undef lib_scan
#define lib_scan no_far_entry_for_lib_scan_on_the_draw_page
#undef lib_pack
#define lib_pack no_far_entry_for_lib_pack_on_the_draw_page
#undef pw_shape
#define pw_shape no_far_entry_for_pw_shape_on_the_draw_page
#undef pw_more
#define pw_more no_far_entry_for_pw_more_on_the_draw_page
#undef pw_find
#define pw_find no_far_entry_for_pw_find_on_the_draw_page
#undef pw_goal
#define pw_goal no_far_entry_for_pw_goal_on_the_draw_page
#undef pw_goal_more
#define pw_goal_more no_far_entry_for_pw_goal_more_on_the_draw_page
#endif
