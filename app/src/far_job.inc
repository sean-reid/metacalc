; The store's routines and the reader's as the check job calls them from the kernel page: one stub
; each, standing on that page. Each has a label of its own, since a stub of the entry page is an
; address on the entry page.
FAR_ENTRY_ENTRY(store_has, ckfar_store_has)
FAR_ENTRY_ENTRY(store_open, ckfar_store_open)
FAR_ENTRY_ENTRY(store_get_next, ckfar_store_get_next)
FAR_ENTRY_ENTRY(store_count_ends, ckfar_store_count_ends)
FAR_ENTRY_ENTRY(store_count_to, ckfar_store_count_to)
FAR_ENTRY_ENTRY(store_set_next, ckfar_store_set_next)
FAR_ENTRY_ENTRY(store_next_zero, ckfar_store_next_zero)
FAR_ENTRY_ENTRY(store_all_ones, ckfar_store_all_ones)
FAR_ENTRY_ENTRY(store_set, ckfar_store_set)
FAR_DATA_ENTRY(lib_read, ckfar_lib_read)
FAR_DATA_ENTRY(lib_assertion_count, ckfar_lib_assertion_count)
