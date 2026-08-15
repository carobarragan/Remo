import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

export type Lang = "es" | "en";
type Dict = Record<string, string>;

const STRINGS: Record<Lang, Dict> = {
  es: {
    "nav.home": "Inicio", "nav.login": "Ingresar", "nav.console": "Consola", "nav.track": "Tracking",

    // Landing
    "ln.meta": "Motor de despacho · Asistencia vial",
    "ln.title": "La grúa correcta, en el menor tiempo real.",
    "ln.sub": "Remo no elige la grúa más cercana. Elige la que llega antes por calles reales —y la que de verdad sirve para tu auto.",
    "ln.cta1": "Pedir una grúa", "ln.cta2": "Ver el motor",
    "ln.stripTitle": "Despacho en curso", "ln.stripStatus": "Unidad asignada",
    "ln.cInc": "Incidente", "ln.cIncSub": "Obelisco, CABA",
    "ln.cVeh": "Vehículo", "ln.cVehVal": "Ford Ka · AB 123 CD", "ln.cVehSub": "Nafta · caja manual",
    "ln.cUnit": "Grúa asignada", "ln.cUnitVal": "Plancha · TOW-07", "ln.cUnitSub": "Compatible · en zona",
    "ln.cEtaSub": "Sobre la red vial",
    "ln.railFlow": "Flujo", "ln.railEngine": "Motor", "ln.railCov": "Cobertura",
    "ln.flowTitle": "De varado a en camino, en dos taps.",
    "ln.s1t": "Contá qué pasó", "ln.s1d": "Un botón, tu voz o dos toques. El GPS ya sabe dónde estás; no hay formularios.",
    "ln.s2t": "Remo elige la grúa", "ln.s2d": "El motor cruza compatibilidad del vehículo, cobertura contractual y tiempo real de llegada.",
    "ln.s3t": "Seguila en vivo", "ln.s3d": "Ves la unidad acercándose sobre el mapa, con una ETA que no está inventada.",
    "ln.engineTitle": "Distancia no es tiempo.",
    "ln.engineBody": "Una grúa a 800 metros en línea recta puede estar del otro lado de la autopista: doce minutos de diferencia. Remo mide la llegada sobre la red vial real, no sobre una recta que miente.",
    "ln.f1t": "Compatibilidad real", "ln.f1d": "Un eléctrico no se remolca de cualquier forma; una caja automática, tampoco. El filtro es duro, no una sugerencia.",
    "ln.f2t": "ETA a nivel de calle", "ln.f2d": "Ruteo sobre la red vial del AMBA: determinista y sin tráfico inventado, así los tiempos son reproducibles.",
    "ln.f3t": "Filtro barato, cálculo caro", "ln.f3d": "Primero, barato, quién está cerca. Después, con precisión, quién llega antes. Nunca al revés.",
    "ln.st1": "candidatos por despacho", "ln.st2": "consulta de ETA, en lote", "ln.st3": "tipos de grúa que discrimina",
    "ln.covTitle": "Pensado para el AMBA.",
    "ln.covBody": "El Riachuelo, las vías, los accesos: acá la línea recta engaña más que en ningún lado. Por eso Remo se prueba con coordenadas reales del área metropolitana.",
    "ln.c1": "Obelisco, CABA", "ln.c2": "Panamericana y colectora", "ln.c3": "Riachuelo, ambas orillas", "ln.c4": "Acceso Oeste, Morón",
    "ln.foot": "Remo es un proyecto de portfolio: un motor de despacho geoespacial real, sin fines comerciales.",

    // Login
    "lg.asideA": "El motor de despacho, ", "lg.asideB": "del lado del operador.",
    "lg.asideFoot": "Operaciones · SLA · Cadena de custodia",
    "lg.kicker": "Consola de operaciones", "lg.title": "Ingresá a Remo", "lg.subtitle": "Acceso para grúeros, talleres y despacho.",
    "lg.email": "Email", "lg.pass": "Contraseña", "lg.forgot": "¿La olvidaste?", "lg.signin": "Ingresar",
    "lg.sep": "o", "lg.magic": "Enviarme un magic link",
    "lg.driverA": "¿Sos conductor? ", "lg.driverLink": "Ingresá con tu patente →",
    "lg.demo": "Pantalla de demostración · sin autenticación real",
    "lg.createDemo": "Crear cuenta demo", "lg.msgOk": "Sesión iniciada",
    "rq.demoNote": "Conectado al backend real · POST /dispatches",
    "rq.title": "Pedir una grúa", "rq.subtitle": "Describí el vehículo; el motor deriva qué grúa sirve.",
    "rq.plate": "Patente", "rq.class": "Clase", "rq.fuel": "Combustible", "rq.drivetrain": "Tracción", "rq.transmission": "Transmisión", "rq.low": "Baja altura (low clearance)", "rq.lat": "Latitud", "rq.lon": "Longitud",
    "rq.loc": "Ubicación del incidente", "rq.gps": "Usar mi ubicación", "rq.gpsLoading": "Obteniendo…", "rq.gpsError": "No se pudo obtener la ubicación", "rq.mapHint": "O tocá el mapa para marcar dónde estás",
    "rq.submit": "Pedir grúa", "rq.sending": "Enviando…",
    "rq.needLogin": "Necesitás iniciar sesión para pedir una grúa.", "rq.needLoginLink": "Ir a ingresar →",
    "rq.resultTitle": "Despacho creado", "rq.status": "Estado", "rq.reqTow": "Grúas que sirven", "rq.caps": "Capacidades necesarias",
    "rq.candTitle": "Grúas disponibles", "rq.candLoading": "Buscando grúas compatibles…", "rq.candNone": "No hay grúas compatibles disponibles en este momento.", "rq.candError": "No se pudieron cargar las grúas disponibles.", "rq.candPlate": "Patente", "rq.candType": "Tipo", "rq.candEta": "ETA", "rq.candMin": "min", "rq.candSec": "seg",
    "nav.request": "Pedir grúa", "nav.myServices": "Mis servicios", "nav.logout": "Salir",
    "ms.title": "Mis servicios", "ms.subtitle": "Ofertas pendientes de despacho.",
    "ms.empty": "No hay ofertas pendientes.", "ms.emptyHint": "Cuando un despacho te necesite, aparecerá acá.", "ms.dispatch": "Despacho", "ms.expired": "Vencida",
    "ms.accept": "Aceptar", "ms.reject": "Rechazar",
    "ms.accepted": "Oferta aceptada", "ms.rejected": "Oferta rechazada",
    "ms.available": "Disponible", "ms.unavailable": "No disponible",
    "ms.historyTitle": "Historial", "ms.statsTotal": "Servicios", "ms.statsAvg": "Promedio",
    "ms.enCamino": "En camino", "ms.enSitio": "En sitio", "ms.completado": "Completado",
    "ms.navGoogle": "Google Maps", "ms.navWaze": "Waze",
    "ms.activeService": "Servicio activo",
    "lg.roleLabel": "Rol de demo", "lg.roleDriver": "Conductor", "lg.roleTowOp": "Grúero", "lg.roleDispatcher": "Despachante",
    "lg.sendCode": "Enviar codigo", "lg.codeSent": "Te enviamos un codigo a", "lg.code": "Codigo de verificacion",
    "lg.verify": "Verificar", "lg.resend": "Reenviar codigo", "lg.chooseRole": "Elegi tu rol", "lg.createAccount": "Crear cuenta",

    // Console
    "co.title": "Operaciones y balance", "co.subtitle": "Todos los despachos, su cumplimiento de SLA y el costo por aseguradora.",
    "co.period": "Últimos 30 días", "co.orgLabel": "Organización",
    "co.kTotal": "Despachos", "co.kVs": "vs. mes anterior", "co.kLive": "En curso", "co.kNow": "ahora mismo",
    "co.kEta": "ETA promedio", "co.kFaster": "más rápido", "co.kSla": "Cumple SLA", "co.kTarget": "objetivo 90%",
    "co.kCost": "Costo período", "co.kArs": "ARS", "co.kBal": "Por cobrar", "co.kPending": "pendiente",
    "co.volTitle": "Despachos por día", "co.volMeta": "14 días", "co.volFrom": "hace 14 días", "co.volPeak": "pico: 31/día", "co.volToday": "hoy: 26",
    "co.dispTitle": "Despachos recientes", "co.dispMeta": "7 de 342",
    "co.colId": "ID", "co.colVeh": "Vehículo", "co.colIns": "Aseguradora", "co.colEta": "ETA prom / real", "co.colSt": "Estado", "co.colCost": "Costo", "co.colDate": "Fecha",
    "co.cancel": "Cancelar", "co.cancelled": "Despacho cancelado",
    "co.offersTitle": "Historial de ofertas", "co.offersLoading": "Cargando…", "co.offersNone": "Sin ofertas para este despacho.",
    "co.offerUnit": "Unidad", "co.offerOutcome": "Resultado", "co.offerAt": "Ofrecida", "co.offerResp": "Respondida",
    "co.sLive": "En curso", "co.sDone": "Entregado", "co.sLate": "Demorado", "co.sCancel": "Cancelado",
    "co.acctTitle": "Costo por aseguradora", "co.acctMeta": "período",
    "co.n1": "118 despachos", "co.n2": "94 despachos", "co.n3": "71 despachos", "co.n4": "59 despachos",
    "co.balSettled": "Liquidado", "co.balPending": "Por cobrar",
    "co.fleetMap": "Mapa de flota", "co.fleetUnits": "unidades conectadas", "co.fleetNone": "Sin unidades conectadas",
    "co.colElapsed": "Transcurrido", "co.colLoc": "Ubicación",
    "co.kUnassigned": "Sin asignar", "co.kUnits": "Grúas conectadas",
    "co.foot": "Datos de demostración. Remo es un proyecto de portfolio; el costo se modela como dato contable, no hay procesamiento de pagos.",

    // Feedback
    "nav.feedback": "Opiniones",
    "fb.title": "Opiniones", "fb.subtitle": "Sugerencias y feedback de la comunidad.",
    "fb.ctaTitle": "Danos tu opinion!", "fb.ctaText": "Tu feedback nos ayuda a mejorar. Contanos que te parecio el servicio o sugeri algo nuevo.",
    "fb.placeholder": "Escribi tu sugerencia...", "fb.send": "Enviar", "fb.yoTambien": "Yo tambien",
    "fb.chatPlaceholder": "Contanos como te fue...", "fb.submit": "Enviar opinion",
    "fb.moodTitle": "Estado de animo", "fb.tagsTitle": "Tags frecuentes", "fb.topSuggestions": "Top sugerencias",

    // Tracking
    "tr.trip": "Servicio #RM-2048", "tr.pill": "En camino", "tr.headline": "Tu grúa está en camino.",
    "tr.min": "min", "tr.arrival": "llega ~ 14:32",
    "tr.mapTitle": "Seguimiento en vivo", "tr.lgTow": "Grúa", "tr.lgYou": "Vos",
    "tr.stepsTitle": "Estado del servicio",
    "tr.st1t": "Solicitado", "tr.st2t": "Grúa asignada", "tr.st3t": "En camino", "tr.st3d": "hace 3 min · acercándose",
    "tr.st4t": "En el lugar", "tr.soon": "estimado 14:32", "tr.st5t": "Entregado", "tr.pend": "pendiente",
    "tr.driverTitle": "Tu grúero", "tr.flatbed": "Plancha", "tr.trips": "1.240 viajes", "tr.call": "Llamar", "tr.msg": "Mensaje",
    "tr.detTitle": "Detalle", "tr.detVeh": "Tu vehículo", "tr.detLoc": "Tu ubicación", "tr.detIns": "Aseguradora", "tr.detCov": "Cobertura total",
    "tr.foot": "Vista de demostración. La grúa se mueve sobre una ruta simulada; en producción, la posición llega en vivo por streaming.",
  },
  en: {
    "nav.home": "Home", "nav.login": "Sign in", "nav.console": "Console", "nav.track": "Tracking",

    "ln.meta": "Dispatch engine · Roadside assistance",
    "ln.title": "The right tow, in the least real time.",
    "ln.sub": "Remo doesn't pick the nearest tow. It picks the one that arrives soonest over real streets — and the one that actually fits your car.",
    "ln.cta1": "Request a tow", "ln.cta2": "See the engine",
    "ln.stripTitle": "Dispatch in progress", "ln.stripStatus": "Unit assigned",
    "ln.cInc": "Incident", "ln.cIncSub": "Obelisco, downtown",
    "ln.cVeh": "Vehicle", "ln.cVehVal": "Ford Ka · AB 123 CD", "ln.cVehSub": "Petrol · manual",
    "ln.cUnit": "Tow assigned", "ln.cUnitVal": "Flatbed · TOW-07", "ln.cUnitSub": "Compatible · in zone",
    "ln.cEtaSub": "Over the road network",
    "ln.railFlow": "Flow", "ln.railEngine": "Engine", "ln.railCov": "Coverage",
    "ln.flowTitle": "From stranded to en route, in two taps.",
    "ln.s1t": "Tell us what happened", "ln.s1d": "One button, your voice, or two taps. GPS already knows where you are — no forms.",
    "ln.s2t": "Remo picks the tow", "ln.s2d": "The engine weighs vehicle compatibility, contractual coverage, and real arrival time.",
    "ln.s3t": "Track it live", "ln.s3d": "Watch the unit approach on the map, with an ETA that isn't made up.",
    "ln.engineTitle": "Distance isn't time.",
    "ln.engineBody": "A tow 800 metres away in a straight line can be across the highway — twelve minutes apart. Remo measures arrival over the real road network, not a straight line that lies.",
    "ln.f1t": "Real compatibility", "ln.f1d": "An EV can't be towed just any way — nor can an automatic. The filter is hard, not a suggestion.",
    "ln.f2t": "Street-level ETA", "ln.f2d": "Routing over the Buenos Aires road network: deterministic, no invented traffic, so times are reproducible.",
    "ln.f3t": "Cheap filter, careful math", "ln.f3d": "First, cheaply, who is near. Then, precisely, who arrives first. Never the other way around.",
    "ln.st1": "candidates per dispatch", "ln.st2": "batched ETA query", "ln.st3": "tow types it tells apart",
    "ln.covTitle": "Built for metro Buenos Aires.",
    "ln.covBody": "The river, the rail lines, the highways: here a straight line deceives more than anywhere. So Remo is tested against real coordinates across the metro area.",
    "ln.c1": "Obelisco, downtown", "ln.c2": "Panamericana & service road", "ln.c3": "Riachuelo, both banks", "ln.c4": "Acceso Oeste, Morón",
    "ln.foot": "Remo is a portfolio project: a real geospatial dispatch engine, not a commercial service.",

    "lg.asideA": "The dispatch engine, ", "lg.asideB": "on the operator's side.",
    "lg.asideFoot": "Operations · SLA · Chain of custody",
    "lg.kicker": "Operations console", "lg.title": "Sign in to Remo", "lg.subtitle": "Access for operators, shops, and dispatch.",
    "lg.email": "Email", "lg.pass": "Password", "lg.forgot": "Forgot it?", "lg.signin": "Sign in",
    "lg.sep": "or", "lg.magic": "Email me a magic link",
    "lg.driverA": "Are you a driver? ", "lg.driverLink": "Sign in with your plate →",
    "lg.demo": "Demo screen · no real authentication",
    "lg.createDemo": "Create demo account", "lg.msgOk": "Signed in",
    "rq.demoNote": "Connected to the real backend · POST /dispatches",
    "rq.title": "Request a tow", "rq.subtitle": "Describe the vehicle; the engine derives which tow fits.",
    "rq.plate": "Plate", "rq.class": "Class", "rq.fuel": "Fuel", "rq.drivetrain": "Drivetrain", "rq.transmission": "Transmission", "rq.low": "Low clearance", "rq.lat": "Latitude", "rq.lon": "Longitude",
    "rq.loc": "Incident location", "rq.gps": "Use my location", "rq.gpsLoading": "Getting location…", "rq.gpsError": "Could not get your location", "rq.mapHint": "Or tap the map to mark where you are",
    "rq.submit": "Request tow", "rq.sending": "Sending…",
    "rq.needLogin": "You need to sign in to request a tow.", "rq.needLoginLink": "Go to sign in →",
    "rq.resultTitle": "Dispatch created", "rq.status": "Status", "rq.reqTow": "Compatible tows", "rq.caps": "Capabilities needed",
    "rq.candTitle": "Available tow units", "rq.candLoading": "Searching compatible units…", "rq.candNone": "No compatible tow units available right now.", "rq.candError": "Could not load available tow units.", "rq.candPlate": "Plate", "rq.candType": "Type", "rq.candEta": "ETA", "rq.candMin": "min", "rq.candSec": "sec",
    "nav.request": "Request tow", "nav.myServices": "My services", "nav.logout": "Sign out",
    "ms.title": "My services", "ms.subtitle": "Pending dispatch offers.",
    "ms.empty": "No pending offers.", "ms.emptyHint": "When a dispatch needs you, it will show up here.", "ms.dispatch": "Dispatch", "ms.expired": "Expired",
    "ms.accept": "Accept", "ms.reject": "Reject",
    "ms.accepted": "Offer accepted", "ms.rejected": "Offer rejected",
    "ms.available": "Available", "ms.unavailable": "Unavailable",
    "ms.historyTitle": "History", "ms.statsTotal": "Services", "ms.statsAvg": "Average",
    "ms.enCamino": "On the way", "ms.enSitio": "On site", "ms.completado": "Completed",
    "ms.navGoogle": "Google Maps", "ms.navWaze": "Waze",
    "ms.activeService": "Active service",
    "lg.roleLabel": "Demo role", "lg.roleDriver": "Driver", "lg.roleTowOp": "Tow operator", "lg.roleDispatcher": "Dispatcher",
    "lg.sendCode": "Send code", "lg.codeSent": "We sent a code to", "lg.code": "Verification code",
    "lg.verify": "Verify", "lg.resend": "Resend code", "lg.chooseRole": "Choose your role", "lg.createAccount": "Create account",

    "co.title": "Operations & balance", "co.subtitle": "Every dispatch, its SLA compliance, and cost per insurer.",
    "co.period": "Last 30 days", "co.orgLabel": "Organization",
    "co.kTotal": "Dispatches", "co.kVs": "vs. last month", "co.kLive": "In progress", "co.kNow": "right now",
    "co.kEta": "Average ETA", "co.kFaster": "faster", "co.kSla": "SLA met", "co.kTarget": "target 90%",
    "co.kCost": "Period cost", "co.kArs": "ARS", "co.kBal": "Receivable", "co.kPending": "pending",
    "co.volTitle": "Dispatches per day", "co.volMeta": "14 days", "co.volFrom": "14 days ago", "co.volPeak": "peak: 31/day", "co.volToday": "today: 26",
    "co.dispTitle": "Recent dispatches", "co.dispMeta": "7 of 342",
    "co.colId": "ID", "co.colVeh": "Vehicle", "co.colIns": "Insurer", "co.colEta": "ETA est / actual", "co.colSt": "Status", "co.colCost": "Cost", "co.colDate": "Date",
    "co.cancel": "Cancel", "co.cancelled": "Dispatch cancelled",
    "co.offersTitle": "Offer history", "co.offersLoading": "Loading…", "co.offersNone": "No offers for this dispatch.",
    "co.offerUnit": "Unit", "co.offerOutcome": "Outcome", "co.offerAt": "Offered", "co.offerResp": "Responded",
    "co.sLive": "In transit", "co.sDone": "Delivered", "co.sLate": "Delayed", "co.sCancel": "Cancelled",
    "co.acctTitle": "Cost per insurer", "co.acctMeta": "period",
    "co.n1": "118 dispatches", "co.n2": "94 dispatches", "co.n3": "71 dispatches", "co.n4": "59 dispatches",
    "co.balSettled": "Settled", "co.balPending": "Receivable",
    "co.fleetMap": "Fleet map", "co.fleetUnits": "units connected", "co.fleetNone": "No units connected",
    "co.colElapsed": "Elapsed", "co.colLoc": "Location",
    "co.kUnassigned": "Unassigned", "co.kUnits": "Units connected",
    "co.foot": "Demo data. Remo is a portfolio project; cost is modeled as an accounting figure — there is no payment processing.",

    // Feedback
    "nav.feedback": "Feedback",
    "fb.title": "Feedback", "fb.subtitle": "Community suggestions and feedback.",
    "fb.ctaTitle": "Share your opinion!", "fb.ctaText": "Your feedback helps us improve. Tell us what you think or suggest something new.",
    "fb.placeholder": "Write your suggestion...", "fb.send": "Submit", "fb.yoTambien": "Me too",
    "fb.chatPlaceholder": "Tell us how it went...", "fb.submit": "Submit review",
    "fb.moodTitle": "Mood", "fb.tagsTitle": "Frequent tags", "fb.topSuggestions": "Top suggestions",

    "tr.trip": "Service #RM-2048", "tr.pill": "On the way", "tr.headline": "Your tow is on the way.",
    "tr.min": "min", "tr.arrival": "arrives ~ 2:32 PM",
    "tr.mapTitle": "Live tracking", "tr.lgTow": "Tow", "tr.lgYou": "You",
    "tr.stepsTitle": "Service status",
    "tr.st1t": "Requested", "tr.st2t": "Tow assigned", "tr.st3t": "On the way", "tr.st3d": "3 min ago · approaching",
    "tr.st4t": "Arrived", "tr.soon": "est. 2:32 PM", "tr.st5t": "Delivered", "tr.pend": "pending",
    "tr.driverTitle": "Your operator", "tr.flatbed": "Flatbed", "tr.trips": "1,240 trips", "tr.call": "Call", "tr.msg": "Message",
    "tr.detTitle": "Details", "tr.detVeh": "Your vehicle", "tr.detLoc": "Your location", "tr.detIns": "Insurer", "tr.detCov": "Full coverage",
    "tr.foot": "Demo view. The tow moves along a simulated route; in production, its position streams in live.",
  },
};

interface LangCtx {
  lang: Lang;
  setLang: (l: Lang) => void;
  t: (key: string) => string;
}

const Ctx = createContext<LangCtx | null>(null);

export function LangProvider({ children }: { children: ReactNode }) {
  const [lang, setLang] = useState<Lang>(() =>
    (navigator.language || "es").toLowerCase().startsWith("en") ? "en" : "es"
  );
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  const t = (key: string) => STRINGS[lang][key] ?? key;
  return <Ctx.Provider value={{ lang, setLang, t }}>{children}</Ctx.Provider>;
}

export function useLang(): LangCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useLang must be used within LangProvider");
  return ctx;
}
