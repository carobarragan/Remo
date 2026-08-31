import { Routes, Route, Navigate } from "react-router-dom";
import { RoleGuard } from "./auth";
import SplashLogin from "./pages/SplashLogin";
import Landing from "./pages/Landing";
import PublicLanding from "./pages/PublicLanding";
import Console from "./pages/Console";
import Tracking from "./pages/Tracking";
import RequestTow from "./pages/RequestTow";
import MyServices from "./pages/MyServices";
import Feedback from "./pages/Feedback";
import { DriverProvider } from "./contexts/DriverContext";
import DriverHome from "./pages/DriverHome";
import DriverChat from "./pages/DriverChat";
import DriverSearch from "./pages/DriverSearch";
import DriverTracking from "./pages/DriverTracking";
import DriverDelivery from "./pages/DriverDelivery";
import DriverReview from "./pages/DriverReview";
import DriverOnboarding from "./pages/DriverOnboarding";
import DriverOperatorChat from "./pages/DriverOperatorChat";
import DriverOperatorProfile from "./pages/DriverOperatorProfile";
import { TowOperatorProvider } from "./contexts/TowOperatorContext";
import TowHome from "./pages/TowHome";
import TowOffer from "./pages/TowOffer";
import TowService from "./pages/TowService";
import TowOnboarding from "./pages/TowOnboarding";
import TowReview from "./pages/TowReview";
import TowLegajo from "./pages/TowLegajo";
import TowReceipt from "./pages/TowReceipt";
import { ConsoleProvider } from "./contexts/ConsoleContext";
import ConsoleShell from "./layouts/ConsoleShell";
import DispatchCenter from "./pages/console/DispatchCenter";
import FleetView from "./pages/console/FleetView";
import ShopsAdmin from "./pages/console/ShopsAdmin";
import BillingView from "./pages/console/BillingView";
import AdminPanel from "./pages/console/AdminPanel";
import Summary from "./pages/console/Summary";
import ServicesList from "./pages/console/ServicesList";
import Claims from "./pages/console/Claims";
import Conciliation from "./pages/console/Conciliation";
import UnitsView from "./pages/console/UnitsView";
import PaymentsView from "./pages/console/PaymentsView";

export default function App() {
  return (
    <Routes>
      <Route path="/" element={<PublicLanding />} />
      <Route path="/login" element={<SplashLogin />} />
      <Route path="/about" element={<Landing />} />
      <Route path="/console-legacy" element={<RoleGuard roles={["dispatcher"]}><Console /></RoleGuard>} />
      <Route path="/console" element={<RoleGuard roles={["dispatcher"]}><ConsoleProvider><ConsoleShell /></ConsoleProvider></RoleGuard>}>
        <Route index element={<Navigate to="dispatch" replace />} />
        <Route path="dispatch" element={<DispatchCenter />} />
        <Route path="fleet" element={<FleetView />} />
        <Route path="shops" element={<ShopsAdmin />} />
        <Route path="billing" element={<BillingView />} />
        <Route path="admin" element={<AdminPanel />} />
        <Route path="summary" element={<Summary />} />
        <Route path="services" element={<ServicesList />} />
        <Route path="claims" element={<Claims />} />
        <Route path="conciliation" element={<Conciliation />} />
        <Route path="units" element={<UnitsView />} />
        <Route path="payments" element={<PaymentsView />} />
      </Route>
      <Route path="/tracking" element={<RoleGuard roles={["driver", "dispatcher"]}><Tracking /></RoleGuard>} />
      <Route path="/request" element={<RoleGuard roles={["driver", "dispatcher"]}><RequestTow /></RoleGuard>} />
      <Route path="/my-services" element={<RoleGuard roles={["tow_operator"]}><MyServices /></RoleGuard>} />
      <Route path="/operator" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowHome /></TowOperatorProvider></RoleGuard>} />
      <Route path="/operator/offer" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowOffer /></TowOperatorProvider></RoleGuard>} />
      <Route path="/operator/service/:id" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowService /></TowOperatorProvider></RoleGuard>} />
      <Route path="/operator/onboarding" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowOnboarding /></TowOperatorProvider></RoleGuard>} />
      <Route path="/operator/review" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowReview /></TowOperatorProvider></RoleGuard>} />
      <Route path="/operator/legajo" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowLegajo /></TowOperatorProvider></RoleGuard>} />
      <Route path="/operator/receipt/:id" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowReceipt /></TowOperatorProvider></RoleGuard>} />
      <Route path="/feedback" element={<RoleGuard roles={["driver", "tow_operator", "dispatcher"]}><Feedback /></RoleGuard>} />
      <Route path="/onboarding" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverOnboarding /></DriverProvider></RoleGuard>} />
      <Route path="/home" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverHome /></DriverProvider></RoleGuard>} />
      <Route path="/request/chat" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverChat /></DriverProvider></RoleGuard>} />
      <Route path="/request/search" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverSearch /></DriverProvider></RoleGuard>} />
      <Route path="/tracking/:id" element={<RoleGuard roles={["driver", "dispatcher"]}><DriverProvider><DriverTracking /></DriverProvider></RoleGuard>} />
      <Route path="/tracking/:id/chat" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverOperatorChat /></DriverProvider></RoleGuard>} />
      <Route path="/tracking/:id/operator" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverOperatorProfile /></DriverProvider></RoleGuard>} />
      <Route path="/delivery/:id" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverDelivery /></DriverProvider></RoleGuard>} />
      <Route path="/review/:id" element={<RoleGuard roles={["driver"]}><DriverProvider><DriverReview /></DriverProvider></RoleGuard>} />
    </Routes>
  );
}
