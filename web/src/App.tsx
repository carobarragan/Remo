import { Routes, Route } from "react-router-dom";
import { RoleGuard } from "./auth";
import Landing from "./pages/Landing";
import Login from "./pages/Login";
import Console from "./pages/Console";
import Tracking from "./pages/Tracking";
import RequestTow from "./pages/RequestTow";
import MyServices from "./pages/MyServices";
import Feedback from "./pages/Feedback";

export default function App() {
  return (
    <Routes>
      <Route path="/" element={<Landing />} />
      <Route path="/login" element={<Login />} />
      <Route path="/console" element={<RoleGuard roles={["dispatcher"]}><Console /></RoleGuard>} />
      <Route path="/tracking" element={<RoleGuard roles={["driver", "dispatcher"]}><Tracking /></RoleGuard>} />
      <Route path="/request" element={<RoleGuard roles={["driver", "dispatcher"]}><RequestTow /></RoleGuard>} />
      <Route path="/my-services" element={<RoleGuard roles={["tow_operator"]}><MyServices /></RoleGuard>} />
      <Route path="/feedback" element={<RoleGuard roles={["driver", "tow_operator", "dispatcher"]}><Feedback /></RoleGuard>} />
    </Routes>
  );
}
