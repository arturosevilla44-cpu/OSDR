pub mod db_connection_pool;
pub mod tables;
mod tables_patch;

pub use db_connection_pool::DatabasePoolError;
pub use db_connection_pool::DbConnection;
pub use db_connection_pool::DbConnectionPoolV2;

/// Generic error type to forward errors from the database
///
/// Useful for functions which only points of failure are the DB calls.
#[derive(Debug, thiserror::Error, PartialEq)]
#[error("an error occurred while querying the database: {0}")]
pub struct DatabaseError(#[from] diesel::result::Error);

/// Combined database error type for operations that can fail with multiple error types
#[derive(Debug, thiserror::Error)]
pub enum DatabaseOperationError {
    #[error("Connection error: {0}")]
    DatabaseConnectionError(#[from] diesel::result::ConnectionError),
    #[error(transparent)]
    DatabaseError(#[from] diesel::result::Error),
    #[error("Pool build error: {0}")]
    PoolBuildError(#[from] crate::db_connection_pool::DatabasePoolBuildError),
    #[error("Pool error: {0}")]
    PoolError(#[from] diesel_async::pooled_connection::deadpool::PoolError),
}
