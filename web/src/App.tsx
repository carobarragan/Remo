import { Routes, Route, Navigate } from "react-router-dom";
import { RoleGuard } from "./auth";
import SplashLogin from "./pages/SplashLogin";
import Landing from "./pages/Landing";
import Console from "./pages/Console";
import Tracking from "./pages/Tracking";
import RequestTow from "./pages/RequestTow";
import MyServices from "./pages/MyServices";
import Feedback from "./pages/Feedback";

export default function App() {
  return (
    <Routes>
      <Route path="/" element={<SplashLogin />} />
      <Route path="/login" element={<Navigate to="/" replace />} />
      <Route path="/about" element={<Landing />} />
      <Route path="/console" element={<RoleGuard roles={["dispatcher"]}><Console /></RoleGuard>} />
      <Route path="/tracking" element={<RoleGuard roles={["driver", "dispatcher"]}><Tracking /></RoleGuard>} />
      <Route path="/request" element={<RoleGuard roles={["driver", "dispatcher"]}><RequestTow /></RoleGuard>} />
      <Route path="/my-services" element={<RoleGuard roles={["tow_operator"]}><MyServices /></RoleGuard>} />
      <Route path="/feedback" element={<RoleGuard roles={["driver", "tow_operator", "dispatcher"]}><Feedback /></RoleGuard>} />
    </Routes>
  );
}
