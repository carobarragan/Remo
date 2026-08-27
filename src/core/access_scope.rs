//! src/core/access_scope.rs
//! Authorization scope threaded through every read. No query runs without one, so an
//! unscoped `find_all` cannot be called by accident. See docs/CONVENCIONES.md 3.5, 7.1.

use uuid::Uuid;

/// What a caller is allowed to see when querying dispatches.
// Each role is a predicate (the WHERE), not a boolean (7.1). Operator/shop/org scopes land
// with their data (assignment, shop, organization); for now only Unrestricted and Driver exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessScope {
    /// Dispatcher/admin: unrestricted visibility across all dispatches.
    Unrestricted,
    /// Driver: only dispatches for vehicles they own (via `vehicle_owner`).
    Driver {
        /// The driver's user id.
        user_id: Uuid,
    },
    /// Organization-scoped: sees data belonging to this org. For now aliases to Unrestricted
    /// in existing repos; will gain its own WHERE clauses when repos are org-aware.
    Organization {
        /// The organization id.
        org_id: Uuid,
    },
}

// End of File
