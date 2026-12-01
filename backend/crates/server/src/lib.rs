//! TechMart server library.
//!
//! Keeping the application in a library (and the binary as a thin wrapper)
//! makes the modules reusable from integration tests, benchmarks and the
//! OpenAPI export command without starting a database connection.

pub mod app;
pub mod constants;
pub mod csv;
pub mod db;
pub mod docs;
pub mod dto;
pub mod error;
pub mod exprs;
pub mod extract;
pub mod queries;
pub mod repository;
pub mod response;
pub mod routes;
pub mod service;
pub mod state;
pub mod ui;
pub mod util;
pub mod validate;
