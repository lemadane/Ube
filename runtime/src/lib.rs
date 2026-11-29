pub mod arguments;
pub mod auth;
pub mod cache;
pub mod collections;
pub mod concurrency;
pub mod datetime;
pub mod exceptions;
pub mod financial;
pub mod gc;
pub mod geo;
pub mod html;
pub mod io;
pub mod json;
pub mod key_value_store;
pub mod logging;
pub mod math;
pub mod memory;
pub mod mockery;
pub mod net;
pub mod observability;
pub mod orm;
pub mod rest_in_peace;
pub mod secrets;
pub mod sequences;
pub mod sessions;
pub mod sql;
pub mod sql_builder;
pub mod sqlite;
pub mod strings;
pub mod testing;
pub mod xml;

#[no_mangle]
pub extern "C" fn ube_runtime_init() {
    // Initialize runtime heap and garbage collector
    gc::ube_gc_init();
    observability::init();
    concurrency::ube_task_scope_enter();
}

#[no_mangle]
pub extern "C" fn ube_runtime_cleanup() {
    concurrency::ube_task_scope_leave();
    concurrency::ube_concurrency_cleanup();
    key_value_store::cleanup();
    xml::cleanup();
    json::cleanup();
    cache::cleanup();
    observability::cleanup();
    orm::cleanup();
    sql_builder::cleanup();
    sql::cleanup();
    sequences::cleanup();
    sqlite::cleanup();
    logging::ube_log_clear();
    sessions::cleanup();
    rest_in_peace::cleanup();
    auth::cleanup();
    mockery::cleanup();
    exceptions::cleanup();
    arguments::cleanup();
    memory::cleanup();
    // The explicit tracing heap is empty after cleanup.
    gc::ube_gc_collect();
}
