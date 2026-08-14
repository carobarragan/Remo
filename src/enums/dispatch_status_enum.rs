//! src/enums/dispatch_status_enum.rs
//! Dispatch state machine (request → shop exit); every query derives from one transition
//! table ([`DispatchStatus::next_states`]) so the rules cannot drift. See docs/ANALISIS.md 5.3.

use std::fmt;

use thiserror::Error;

use crate::enums::role_enum::Role;

/// Lifecycle state of a dispatch (one tow/assistance job). Happy path runs
/// `Requested → … → ExitedShop`; cancellation only from active dispatch states. 5.3.
// Chain of custody (5.3): `Delivered` is declared by the tow operator and `EnteredShop`
// confirmed by the shop — two separate actors on purpose. That actor check is authorization,
// enforced in the dispatch layer (7.1), not here: this type only decides legal state shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DispatchStatus {
    /// The incident was reported; no tow has been assigned yet.
    Requested,
    /// An offer is pending to a tow operator.
    Offered,
    /// A tow accepted the offer and is committed to the job.
    Assigned,
    /// The tow is driving to the incident site.
    OnRoute,
    /// The tow has arrived at the incident site.
    OnSite,
    /// The vehicle is loaded and being hauled.
    Towing,
    /// The tow operator declares the vehicle handed off at the destination.
    Delivered,
    /// The shop confirms it received the vehicle into custody.
    EnteredShop,
    /// Terminal: the vehicle left the shop. Remo tracks custody, not repair (4).
    ExitedShop,
    /// Terminal: the dispatch was cancelled before delivery.
    Cancelled,
    /// Terminal: all retry attempts exhausted, no operator available.
    Unserviceable,
}

impl DispatchStatus {
    /// The states this one may legally move to. This is the single source of truth for the
    /// whole machine; the terminal states return an empty slice.
    #[must_use]
    pub fn next_states(self) -> &'static [DispatchStatus] {
        use DispatchStatus::{
            Assigned, Cancelled, Delivered, EnteredShop, ExitedShop, Offered, OnRoute, OnSite,
            Requested, Towing, Unserviceable,
        };
        match self {
            // A dispatcher may manually assign (bypassing offer cycle) or go through Offered.
            Requested => &[Offered, Assigned, Cancelled],
            // Offer cycle: retry (Offered), accept (Assigned), roll back (Requested),
            // exhaust retries (Unserviceable), or cancel.
            Offered => &[Assigned, Offered, Requested, Unserviceable, Cancelled],
            Assigned => &[OnRoute, Cancelled],
            OnRoute => &[OnSite, Cancelled],
            OnSite => &[Towing, Cancelled],
            Towing => &[Delivered, Cancelled],
            // Once the vehicle is handed off, the custody chain runs to completion:
            // cancellation is no longer meaningful, so it is not offered here.
            Delivered => &[EnteredShop],
            EnteredShop => &[ExitedShop],
            ExitedShop | Cancelled | Unserviceable => &[],
        }
    }

    /// True if no transition leaves this state (`ExitedShop`, `Cancelled`).
    #[must_use]
    pub fn is_terminal(self) -> bool {
        self.next_states().is_empty()
    }

    /// True if the dispatch may still be cancelled from this state.
    #[must_use]
    pub fn is_cancellable(self) -> bool {
        self.next_states().contains(&DispatchStatus::Cancelled)
    }

    /// True if moving to `next` is a legal transition.
    #[must_use]
    pub fn can_transition_to(self, next: DispatchStatus) -> bool {
        self.next_states().contains(&next)
    }

    /// Moves to `next`, returning it on success.
    /// # Errors
    /// [`TransitionError::Illegal`] if `next` is not a legal successor of `self`.
    pub fn transition_to(self, next: DispatchStatus) -> Result<DispatchStatus, TransitionError> {
        if self.can_transition_to(next) {
            Ok(next)
        } else {
            Err(TransitionError::Illegal {
                from: self,
                to: next,
            })
        }
    }

    /// Canonical snake_case form, stable across persistence, logs and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        use DispatchStatus::{
            Assigned, Cancelled, Delivered, EnteredShop, ExitedShop, Offered, OnRoute, OnSite,
            Requested, Towing, Unserviceable,
        };
        match self {
            Requested => "requested",
            Offered => "offered",
            Assigned => "assigned",
            OnRoute => "on_route",
            OnSite => "on_site",
            Towing => "towing",
            Delivered => "delivered",
            EnteredShop => "entered_shop",
            ExitedShop => "exited_shop",
            Cancelled => "cancelled",
            Unserviceable => "unserviceable",
        }
    }

    /// Parses the canonical text form back into a status (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownStatus`](UnknownStatus) if the text matches no known status.
    pub fn parse(text: &str) -> Result<Self, UnknownStatus> {
        use DispatchStatus::{
            Assigned, Cancelled, Delivered, EnteredShop, ExitedShop, Offered, OnRoute, OnSite,
            Requested, Towing, Unserviceable,
        };
        match text {
            "requested" => Ok(Requested),
            "offered" => Ok(Offered),
            "assigned" => Ok(Assigned),
            "on_route" => Ok(OnRoute),
            "on_site" => Ok(OnSite),
            "towing" => Ok(Towing),
            "delivered" => Ok(Delivered),
            "entered_shop" => Ok(EnteredShop),
            "exited_shop" => Ok(ExitedShop),
            "cancelled" => Ok(Cancelled),
            "unserviceable" => Ok(Unserviceable),
            other => Err(UnknownStatus(other.to_string())),
        }
    }

    /// Roles allowed to move a dispatch INTO this state (the transition's actor). See 5.2.
    #[must_use]
    pub fn authorized_roles(self) -> &'static [Role] {
        use DispatchStatus::{
            Assigned, Cancelled, Delivered, EnteredShop, ExitedShop, Offered, OnRoute, OnSite,
            Requested, Towing, Unserviceable,
        };
        use Role::{Dispatcher, Driver, ShopStaff, TowOperator};
        match self {
            Assigned | OnRoute | OnSite | Towing | Delivered => &[TowOperator],
            EnteredShop | ExitedShop => &[ShopStaff],
            Cancelled => &[Driver, Dispatcher, TowOperator],
            Requested => &[Driver, Dispatcher],
            // System-driven; Dispatcher is the fallback actor.
            Offered | Unserviceable => &[Dispatcher],
        }
    }
}

/// Lets SQLx decode the `status` text column straight into a [`DispatchStatus`].
impl TryFrom<String> for DispatchStatus {
    type Error = UnknownStatus;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        DispatchStatus::parse(&text)
    }
}

/// A stored/received status string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known dispatch status")]
pub struct UnknownStatus(pub String);

impl fmt::Display for DispatchStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Reasons a state transition is rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransitionError {
    /// The target state is not a legal successor of the current one.
    #[error("illegal dispatch transition: `{from}` cannot move to `{to}`")]
    Illegal {
        /// The state the dispatch is in.
        from: DispatchStatus,
        /// The state that was requested.
        to: DispatchStatus,
    },
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each legal step of the happy path, from request through offer cycle to shop exit
    /// Expectation:
    /// Every step is accepted and lands on the documented next state
    #[rstest]
    #[case(DispatchStatus::Requested, DispatchStatus::Offered)]
    #[case(DispatchStatus::Offered, DispatchStatus::Assigned)]
    #[case(DispatchStatus::Assigned, DispatchStatus::OnRoute)]
    #[case(DispatchStatus::OnRoute, DispatchStatus::OnSite)]
    #[case(DispatchStatus::OnSite, DispatchStatus::Towing)]
    #[case(DispatchStatus::Towing, DispatchStatus::Delivered)]
    #[case(DispatchStatus::Delivered, DispatchStatus::EnteredShop)]
    #[case(DispatchStatus::EnteredShop, DispatchStatus::ExitedShop)]
    fn when_transition_along_happy_path_should_advance(
        #[case] from: DispatchStatus,
        #[case] to: DispatchStatus,
    ) {
        assert_eq!(Ok(to), from.transition_to(to));
    }

    /// Scenario:
    /// Dispatcher manually assigns without going through the offer cycle
    /// Expectation:
    /// Requested → Assigned is accepted (manual assignment bypass)
    #[test]
    fn when_dispatcher_manually_assigns_should_bypass_offer_cycle() {
        assert_eq!(
            Ok(DispatchStatus::Assigned),
            DispatchStatus::Requested.transition_to(DispatchStatus::Assigned)
        );
    }

    /// Scenario:
    /// Cancellation requested from each active dispatch state
    /// Expectation:
    /// The state reports itself cancellable and the transition is accepted
    #[rstest]
    #[case(DispatchStatus::Requested)]
    #[case(DispatchStatus::Offered)]
    #[case(DispatchStatus::Assigned)]
    #[case(DispatchStatus::OnRoute)]
    #[case(DispatchStatus::OnSite)]
    #[case(DispatchStatus::Towing)]
    fn when_cancel_from_active_state_should_be_allowed(#[case] from: DispatchStatus) {
        assert!(from.is_cancellable());
        assert_eq!(
            Ok(DispatchStatus::Cancelled),
            from.transition_to(DispatchStatus::Cancelled)
        );
    }

    /// Scenario:
    /// Cancellation requested once the vehicle has been handed off
    /// Expectation:
    /// Custody states are not cancellable and reject the transition
    #[rstest]
    #[case(DispatchStatus::Delivered)]
    #[case(DispatchStatus::EnteredShop)]
    fn when_cancel_after_delivery_should_be_rejected(#[case] from: DispatchStatus) {
        assert!(!from.is_cancellable());
        assert!(matches!(
            from.transition_to(DispatchStatus::Cancelled),
            Err(TransitionError::Illegal { .. })
        ));
    }

    /// Scenario:
    /// A transition that skips a step or jumps backwards
    /// Expectation:
    /// Rejected with an Illegal error carrying both endpoints
    #[rstest]
    #[case(DispatchStatus::Requested, DispatchStatus::Towing)] // skips ahead
    #[case(DispatchStatus::OnSite, DispatchStatus::Requested)] // moves backwards
    #[case(DispatchStatus::Assigned, DispatchStatus::Delivered)] // skips ahead
    #[case(DispatchStatus::Offered, DispatchStatus::Towing)] // skips ahead from offer
    fn when_transition_is_not_a_legal_successor_should_fail(
        #[case] from: DispatchStatus,
        #[case] to: DispatchStatus,
    ) {
        assert_eq!(
            Err(TransitionError::Illegal { from, to }),
            from.transition_to(to)
        );
    }

    /// Scenario:
    /// The terminal states are asked to move anywhere
    /// Expectation:
    /// They report terminal, expose no successors, and reject every transition
    #[rstest]
    #[case(DispatchStatus::ExitedShop)]
    #[case(DispatchStatus::Cancelled)]
    #[case(DispatchStatus::Unserviceable)]
    fn when_state_is_terminal_should_have_no_transitions(#[case] from: DispatchStatus) {
        assert!(from.is_terminal());
        assert!(from.next_states().is_empty());
        assert!(!from.is_cancellable());
        assert!(matches!(
            from.transition_to(DispatchStatus::Assigned),
            Err(TransitionError::Illegal { .. })
        ));
    }

    /// Scenario:
    /// Non-terminal states are inspected for the terminal flag
    /// Expectation:
    /// None of the active or custody states report as terminal
    #[rstest]
    #[case(DispatchStatus::Requested)]
    #[case(DispatchStatus::Offered)]
    #[case(DispatchStatus::Towing)]
    #[case(DispatchStatus::Delivered)]
    #[case(DispatchStatus::EnteredShop)]
    fn when_state_is_not_terminal_should_report_false(#[case] status: DispatchStatus) {
        assert!(!status.is_terminal());
    }

    /// Scenario:
    /// The actor authorized for each kind of transition target
    /// Expectation:
    /// Tow path needs a tow operator; shop steps need shop staff; cancel allows the driver
    #[test]
    fn when_checking_authorized_roles_should_match_the_matrix() {
        assert_eq!(
            &[Role::TowOperator],
            DispatchStatus::Delivered.authorized_roles()
        );
        assert_eq!(
            &[Role::ShopStaff],
            DispatchStatus::EnteredShop.authorized_roles()
        );
        assert!(
            DispatchStatus::Cancelled
                .authorized_roles()
                .contains(&Role::Driver)
        );
    }

    /// Scenario:
    /// Each state rendered to its canonical string
    /// Expectation:
    /// The snake_case form matches the domain vocabulary
    #[rstest]
    #[case(DispatchStatus::Requested, "requested")]
    #[case(DispatchStatus::Offered, "offered")]
    #[case(DispatchStatus::Assigned, "assigned")]
    #[case(DispatchStatus::OnRoute, "on_route")]
    #[case(DispatchStatus::OnSite, "on_site")]
    #[case(DispatchStatus::Towing, "towing")]
    #[case(DispatchStatus::Delivered, "delivered")]
    #[case(DispatchStatus::EnteredShop, "entered_shop")]
    #[case(DispatchStatus::ExitedShop, "exited_shop")]
    #[case(DispatchStatus::Cancelled, "cancelled")]
    #[case(DispatchStatus::Unserviceable, "unserviceable")]
    fn when_display_status_should_render_canonical_form(
        #[case] status: DispatchStatus,
        #[case] expected: &str,
    ) {
        assert_eq!(expected, status.as_str());
        assert_eq!(expected, status.to_string());
    }

    #[rstest]
    #[case("requested", DispatchStatus::Requested)]
    #[case("assigned", DispatchStatus::Assigned)]
    #[case("on_route", DispatchStatus::OnRoute)]
    #[case("towing", DispatchStatus::Towing)]
    #[case("exited_shop", DispatchStatus::ExitedShop)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: DispatchStatus) {
        assert_eq!(Ok(expected), DispatchStatus::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(DispatchStatus::try_from("flying".to_string()).is_err());
    }
}

// End of File
