import { Routes, Route } from "react-router-dom";
import Landing from "./pages/Landing";
import Login from "./pages/Login";
import Console from "./pages/Console";
import Tracking from "./pages/Tracking";
import RequestTow from "./pages/RequestTow";

// Route table. See web/README.md.
export default function App() {
  return (
    <Routes>
      <Route path="/" element={<Landing />} />
      <Route path="/login" element={<Login />} />
      <Route path="/console" element={<Console />} />
      <Route path="/tracking" element={<Tracking />} />
      <Route path="/request" element={<RequestTow />} />
    </Routes>
  );
}
