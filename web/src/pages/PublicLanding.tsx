import { useEffect, useRef, useState, useCallback } from "react";

/* ── Sequence data ───────────────────────────────────────── */

const STEPS = [
  { time: "14:02", title: "Se queda en la ruta", desc: "Pide la grúa desde la app con dos toques. El GPS y la cobertura se resuelven solos.", alt: "Auto detenido en la banquina de una ruta al atardecer con balizas triangulares" },
  { time: "14:06", title: "La grúa ya salió", desc: "Se le ofreció a 6 grúas cercanas. Martín aceptó en 90 segundos.", alt: "Notificación de despacho con el mapa mostrando la grúa asignada en camino" },
  { time: "14:29", title: "Llega en 27 minutos", desc: "El asegurado la vio venir en el mapa todo el tiempo. Cero llamados al call center.", alt: "Grúa de auxilio llegando al auto varado en la ruta, vista desde atrás del vehículo" },
  { time: "14:31", title: "Antes de tocar el auto", desc: "Cuatro fotos obligatorias con hora y GPS. Es lo que cierra un reclamo sin peritaje.", alt: "Gruista tomando fotos del estado del vehículo antes de la carga con la app" },
  { time: "14:38", title: "Carga sobre plancha", desc: "El sistema mandó una plancha porque la ficha del vehículo dice tracción delantera.", alt: "Vehículo siendo subido a la plancha de la grúa con rampa hidráulica" },
  { time: "14:44", title: "Asegurado y en marcha", desc: "El asegurado confirma con un código de cuatro dígitos. Queda registrado quién entregó qué.", alt: "Pantalla del celular mostrando código de confirmación de entrega del vehículo" },
  { time: "14:52", title: "En traslado", desc: "Recorrido completo por GPS. Si hay un desvío, el despacho lo ve.", alt: "Vista aérea de la grúa trasladando el vehículo por la autopista con recorrido GPS" },
  { time: "15:04", title: "Entregado", desc: "Fotos de destino, código validado, servicio cerrado. La aseguradora ya lo tiene en su panel.", alt: "Vehículo entregado en el taller de destino con fotos finales de documentación" },
];

/* ── Canvas video player: crossfade continuo entre imágenes ── */
// 3s por imagen visible + 1s de crossfade = 4s por paso, loop infinito

const HOLD = 1000;       // ms que se mantiene cada imagen
const FADE = 500;         // ms de crossfade entre imágenes
const CYCLE = HOLD + FADE; // 4s por paso
const TOTAL = CYCLE * STEPS.length; // duración total del loop

function useCanvasVideo(canvasRef: React.RefObject<HTMLCanvasElement | null>) {
  const images = useRef<HTMLImageElement[]>([]);
  const loaded = useRef(0);
  const rafId = useRef(0);
  const startTime = useRef(0);
  const [currentStep, setCurrentStep] = useState(0);
  const pausedRef = useRef(false);
  const pauseOffset = useRef(0);

  useEffect(() => {
    // Preload all images
    images.current = STEPS.map((_, i) => {
      const img = new Image();
      img.src = `/assets/seq-0${i + 1}.png`;
      img.onload = () => { loaded.current++; };
      return img;
    });

    startTime.current = performance.now();

    const draw = (now: number) => {
      const canvas = canvasRef.current;
      if (!canvas || loaded.current < STEPS.length) {
        rafId.current = requestAnimationFrame(draw);
        return;
      }

      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      // Adjust canvas size to match first image aspect ratio
      const img0 = images.current[0];
      if (canvas.width !== img0.naturalWidth || canvas.height !== img0.naturalHeight) {
        canvas.width = img0.naturalWidth;
        canvas.height = img0.naturalHeight;
      }

      const elapsed = pausedRef.current
        ? pauseOffset.current
        : (now - startTime.current + pauseOffset.current);
      const t = elapsed % TOTAL;
      const stepFloat = t / CYCLE;
      const stepIdx = Math.floor(stepFloat) % STEPS.length;
      const inStep = t - stepIdx * CYCLE; // ms into current step

      // Clear
      ctx.clearRect(0, 0, canvas.width, canvas.height);

      // Draw current image
      ctx.globalAlpha = 1;
      ctx.drawImage(images.current[stepIdx], 0, 0, canvas.width, canvas.height);

      // If in the crossfade zone, blend next image on top
      if (inStep > HOLD) {
        const fadeProgress = (inStep - HOLD) / FADE;
        const nextIdx = (stepIdx + 1) % STEPS.length;
        ctx.globalAlpha = fadeProgress;
        ctx.drawImage(images.current[nextIdx], 0, 0, canvas.width, canvas.height);
        ctx.globalAlpha = 1;
      }

      setCurrentStep(stepIdx);
      rafId.current = requestAnimationFrame(draw);
    };

    rafId.current = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(rafId.current);
  }, [canvasRef]);

  const pause = useCallback(() => {
    pauseOffset.current = performance.now() - startTime.current + pauseOffset.current;
    startTime.current = performance.now();
    pausedRef.current = true;
  }, []);

  const resume = useCallback(() => {
    startTime.current = performance.now();
    pausedRef.current = false;
  }, []);

  const goTo = useCallback((i: number) => {
    pauseOffset.current = i * CYCLE;
    startTime.current = performance.now();
    pausedRef.current = false;
  }, []);

  return { currentStep, pause, resume, goTo };
}

/* ── Component ───────────────────────────────────────────── */

export default function PublicLanding() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { currentStep, pause, resume, goTo } = useCanvasVideo(canvasRef);
  const [menuOpen, setMenuOpen] = useState(false);

  return (
    <div className="pl">
      {/* ── 1. Header ──────────────────────────────────────── */}
      <header className="pl-header">
        <div className="pl-wrap pl-header__inner">
          <a href="/" className="pl-header__logo">REMO</a>
          <nav className="pl-header__nav">
            <a href="#como-funciona" className="pl-header__link">Cómo funciona</a>
            <a href="#aseguradoras" className="pl-header__link">Para aseguradoras</a>
            <a href="#gruas" className="pl-header__link">Para grúas</a>
            <a href="#demo" className="pl-btn pl-btn--border pl-header__cta">Pedir una demo</a>
            <a href="/login" className="pl-header__link">Iniciar sesión</a>
          </nav>
          <button
            className="pl-hamburger"
            onClick={() => setMenuOpen(!menuOpen)}
            aria-label="Menú"
            aria-expanded={menuOpen}
          >
            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              {menuOpen
                ? <path d="M6 6l12 12M6 18L18 6" />
                : <><path d="M4 7h16" /><path d="M4 12h16" /><path d="M4 17h16" /></>
              }
            </svg>
          </button>
        </div>
      </header>

      {/* Mobile nav */}
      <div className={`pl-mobile-nav${menuOpen ? " pl-mobile-nav--open" : ""}`}>
        <a href="#como-funciona" className="pl-header__link" onClick={() => setMenuOpen(false)}>Cómo funciona</a>
        <a href="#aseguradoras" className="pl-header__link" onClick={() => setMenuOpen(false)}>Para aseguradoras</a>
        <a href="#gruas" className="pl-header__link" onClick={() => setMenuOpen(false)}>Para grúas</a>
        <a href="#demo" className="pl-btn pl-btn--amber" onClick={() => setMenuOpen(false)}>Pedir una demo</a>
        <a href="/login" className="pl-header__link" onClick={() => setMenuOpen(false)}>Iniciar sesión</a>
      </div>

      {/* ── 2. Hero ────────────────────────────────────────── */}
      <section className="pl-hero">
        <div className="pl-wrap">
          <div className="pl-hero__grid">
            <div>
              <p className="pl-mono pl-hero__kicker">ASISTENCIA EN RUTA &middot; ARGENTINA</p>
              <h1 className="pl-title">Cuatro horas en la banquina, y la queja es para vos</h1>
              <p className="pl-hero__body">
                El acarreo es tercerizado, pero el reclamo llega a tu marca. Remo despacha con la red que ya tenés,
                mide cada minuto y guarda la evidencia fotográfica de cada traslado. Vos ves el cumplimiento en vivo;
                tu asegurado ve dónde está su grúa.
              </p>
              <div className="pl-hero__ctas">
                <a href="#demo" className="pl-btn pl-btn--amber">Pedir una demo</a>
                <a href="#aseguradoras" className="pl-btn pl-btn--border">Ver el panel</a>
              </div>
              <div className="pl-hero__stats">
                <div>
                  <div className="pl-hero__stat-value">4 a 5 h</div>
                  <div className="pl-hero__stat-label">ESPERA HOY,<br />SEGÚN BRÓKERS</div>
                </div>
                <div>
                  <div className="pl-hero__stat-value">7.000</div>
                  <div className="pl-hero__stat-label">PEDIDOS POR MES<br />EN TEMPORADA</div>
                </div>
                <div>
                  <div className="pl-hero__stat-value">7 fotos</div>
                  <div className="pl-hero__stat-label">POR SERVICIO,<br />CON GPS Y HORA</div>
                </div>
              </div>
            </div>

            {/* Phone mockup */}
            <div className="pl-phone">
              <div className="pl-phone__header">
                <span className="pl-phone__logo">REMO</span>
                <span className="pl-phone__sos">SOS</span>
              </div>
              <div className="pl-phone__map">
                <span className="pl-phone__map-label">MAPA EN VIVO</span>
              </div>
              <div className="pl-phone__status">
                <div>
                  <span className="pl-phone__dot" />
                  <span className="pl-phone__status-label">EN CAMINO</span>
                </div>
                <div className="pl-phone__eta">
                  <span className="pl-phone__eta-num">12</span>
                  <span className="pl-phone__eta-unit">minutos</span>
                </div>
                <div className="pl-phone__progress">
                  <div className="pl-phone__progress-bar" />
                </div>
              </div>
              <div className="pl-phone__operator">
                <div className="pl-phone__avatar" />
                <div>
                  <div className="pl-phone__op-name">Martín Quiroga</div>
                  <div className="pl-phone__op-detail">PLANCHA &middot; AB 422 K2</div>
                </div>
              </div>
              <div className="pl-phone__coverage">
                <span className="pl-phone__coverage-text">La Caja cubre este viaje</span>
                <span className="pl-phone__coverage-price">$ 0</span>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ── 3. Logo bar ────────────────────────────────────── */}
      <section className="pl-logos">
        <div className="pl-wrap">
          <div className="pl-logos__inner">
            <span className="pl-mono pl-logos__label">DESPACHANDO PARA</span>
            <div className="pl-logos__grid">
              {/* reemplazar por logos reales de aseguradoras */}
              <div className="pl-logos__placeholder" />
              <div className="pl-logos__placeholder" />
              <div className="pl-logos__placeholder" />
              <div className="pl-logos__placeholder" />
            </div>
          </div>
        </div>
      </section>

      {/* ── 4. El problema ─────────────────────────────────── */}
      <section className="pl-problem" id="como-funciona">
        <div className="pl-wrap">
          <p className="pl-mono" style={{ marginBottom: 20 }}>EL PROBLEMA</p>
          <h2 className="pl-title pl-problem__title">
            El costo no está en la grúa. Está en no saber qué pasó.
          </h2>
          <div className="pl-problem__grid">
            <div className="pl-problem__col">
              <h3>El asegurado llama tres veces</h3>
              <p>Nadie le sabe decir cuándo llega la grúa. Cada llamada es un costo de call center y una encuesta de satisfacción perdida.</p>
            </div>
            <div className="pl-problem__col">
              <h3>El reclamo por daño no se puede probar</h3>
              <p>Sin fotos del antes y el después, se paga el arreglo o se pierde el cliente. Un peritaje cuesta más que el rayón.</p>
            </div>
            <div className="pl-problem__col">
              <h3>La conciliación tarda dos semanas</h3>
              <p>Planillas y mails entre operaciones y liquidaciones para saber qué se hizo y a cuánto.</p>
            </div>
          </div>
        </div>
      </section>

      {/* ── 5. Secuencia — video canvas ────────────────────── */}
      <section className="pl-seq">
        <div className="pl-wrap pl-seq__header">
          <p className="pl-mono">EL SERVICIO, DE PUNTA A PUNTA</p>
          <h2 className="pl-title">De la banquina al taller, con todo registrado</h2>
          <p>Un servicio real, minuto por minuto.</p>
        </div>

        <div className="pl-wrap">
          <div
            className="pl-seq__player"
            onMouseEnter={pause}
            onMouseLeave={resume}
          >
            <canvas
              ref={canvasRef}
              className="pl-seq__canvas"
              role="img"
              aria-label={STEPS[currentStep].alt}
            />
            <div className="pl-seq__dots">
              {STEPS.map((_, i) => (
                <button
                  key={i}
                  className={`pl-seq__dot${i <= currentStep ? " pl-seq__dot--active" : ""}`}
                  onClick={() => goTo(i)}
                  aria-label={`Paso ${i + 1}: ${STEPS[i].title}`}
                />
              ))}
            </div>
            <div className="pl-seq__info">
              <span className="pl-seq__time">{STEPS[currentStep].time}</span>
              <div className="pl-seq__text">
                <h3>{STEPS[currentStep].title}</h3>
                <p>{STEPS[currentStep].desc}</p>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ── 6. Para la aseguradora ─────────────────────────── */}
      <section className="pl-insurer" id="aseguradoras">
        <div className="pl-wrap">
          <p className="pl-mono" style={{ marginBottom: 20 }}>PARA LA ASEGURADORA</p>
          <div className="pl-insurer__grid">
            <div>
              <h2 className="pl-title pl-insurer__title">
                Un panel que te dice si el SLA se cumple, y por qué no
              </h2>
              <ul className="pl-insurer__checks">
                <li className="pl-insurer__check">
                  <span className="pl-insurer__check-icon">&#10003;</span>
                  <span>Cumplimiento medido servicio por servicio, con la causa exacta de cada incumplimiento</span>
                </li>
                <li className="pl-insurer__check">
                  <span className="pl-insurer__check-icon">&#10003;</span>
                  <span>Espera por zona, para saber dónde te falta red antes de que sea un reclamo</span>
                </li>
                <li className="pl-insurer__check">
                  <span className="pl-insurer__check-icon">&#10003;</span>
                  <span>Conciliación mensual: aprobás en lote lo que está en orden y discutís solo lo observado</span>
                </li>
              </ul>
            </div>

            {/* Browser mockup */}
            <div className="pl-browser">
              <div className="pl-browser__bar">
                <div className="pl-browser__dots">
                  <div className="pl-browser__dot" />
                  <div className="pl-browser__dot" />
                  <div className="pl-browser__dot" />
                </div>
                <span className="pl-browser__url">lacaja.remo.app/panel</span>
                <span className="pl-browser__badge">DEMO</span>
              </div>
              <div className="pl-browser__body">
                <div className="pl-kpis">
                  <div className="pl-kpi">
                    <div className="pl-kpi__label">SLA</div>
                    <div className="pl-kpi__value pl-kpi__value--green">94,2<span className="pl-kpi__unit">%</span></div>
                  </div>
                  <div className="pl-kpi">
                    <div className="pl-kpi__label">ESPERA</div>
                    <div className="pl-kpi__value pl-kpi__value--default">31<span className="pl-kpi__unit">min</span></div>
                  </div>
                  <div className="pl-kpi">
                    <div className="pl-kpi__label">SERVICIOS</div>
                    <div className="pl-kpi__value pl-kpi__value--default">118</div>
                  </div>
                  <div className="pl-kpi">
                    <div className="pl-kpi__label">RECLAMOS</div>
                    <div className="pl-kpi__value pl-kpi__value--red">2</div>
                  </div>
                </div>
                <div className="pl-bars__header">ESPERA POR ZONA &middot; DATOS DE DEMOSTRACIÓN</div>
                {([
                  { label: "CABA", value: 18, pct: 30, color: "green" },
                  { label: "GBA Sur", value: 26, pct: 43, color: "green" },
                  { label: "Ruta 2", value: 39, pct: 65, color: "amber" },
                  { label: "Ruta 11", value: 52, pct: 87, color: "red" },
                ] as const).map((bar) => (
                  <div className="pl-bar" key={bar.label}>
                    <span className="pl-bar__label">{bar.label}</span>
                    <div className="pl-bar__track">
                      <div
                        className={`pl-bar__fill pl-bar__fill--${bar.color}`}
                        style={{ width: `${bar.pct}%` }}
                      />
                    </div>
                    <span className="pl-bar__value">{bar.value} min</span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ── 7. La evidencia ────────────────────────────────── */}
      <section className="pl-evidence">
        <div className="pl-wrap">
          <p className="pl-mono" style={{ marginBottom: 20 }}>LA EVIDENCIA</p>
          <h2 className="pl-title pl-evidence__title">
            Siete fotos con hora y GPS cierran un reclamo sin peritaje
          </h2>
          <div className="pl-evidence__grid">
            <div className="pl-evidence__card">
              <div className="pl-evidence__thumb">
                <span className="pl-evidence__thumb-icon">&#x1F4F7;</span>
              </div>
              <div className="pl-evidence__meta">
                <div className="pl-evidence__label">
                  <span className="pl-evidence__tag">FRENTE</span>
                  <span className="pl-evidence__time">14:29</span>
                </div>
                <p className="pl-evidence__desc">Estado del frente antes de la carga. Hora y coordenadas GPS embebidas.</p>
              </div>
            </div>
            <div className="pl-evidence__card">
              <div className="pl-evidence__thumb">
                <span className="pl-evidence__thumb-icon">&#x1F4F7;</span>
              </div>
              <div className="pl-evidence__meta">
                <div className="pl-evidence__label">
                  <span className="pl-evidence__tag">LATERAL</span>
                  <span className="pl-evidence__time">14:29</span>
                </div>
                <p className="pl-evidence__desc">Vista lateral completa. Registra cualquier daño preexistente.</p>
              </div>
            </div>
            <div className="pl-evidence__card">
              <div className="pl-evidence__thumb">
                <span className="pl-evidence__thumb-icon">&#x1F4F7;</span>
              </div>
              <div className="pl-evidence__meta">
                <div className="pl-evidence__label">
                  <span className="pl-evidence__tag">ENTREGA</span>
                  <span className="pl-evidence__time">15:03</span>
                </div>
                <p className="pl-evidence__desc">Foto en el punto de entrega. Confirma que llegó al destino correcto.</p>
              </div>
            </div>
            <div className="pl-evidence__card pl-evidence__card--highlight">
              <div className="pl-evidence__thumb">
                <span className="pl-evidence__thumb-icon" style={{ fontSize: 28 }}>&#x1F512;</span>
              </div>
              <div className="pl-evidence__meta">
                <div className="pl-evidence__label">
                  <span className="pl-evidence__tag">CÓDIGO 4719</span>
                  <span className="pl-evidence__validated">VALIDADO</span>
                </div>
                <p className="pl-evidence__desc">El asegurado confirmó la entrega con su código personal de 4 dígitos.</p>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* ── 8. Cómo entra ──────────────────────────────────── */}
      <section className="pl-onboard" id="gruas">
        <div className="pl-wrap">
          <p className="pl-mono" style={{ marginBottom: 20 }}>INTEGRACIÓN</p>
          <h2 className="pl-title pl-onboard__title">Con la red de grúas que ya tenés</h2>
          <div className="pl-onboard__steps">
            <div className="pl-onboard__step">
              <div className="pl-onboard__num">01</div>
              <h3>Damos de alta tus prestadores</h3>
              <p>Unidades, capacidades y papeles. Una grúa con la VTV vencida no recibe viajes.</p>
            </div>
            <div className="pl-onboard__step">
              <div className="pl-onboard__num">02</div>
              <h3>Conectamos tu cartera</h3>
              <p>Con la patente se verifica la cobertura sola. El asegurado no llena un formulario.</p>
            </div>
            <div className="pl-onboard__step">
              <div className="pl-onboard__num">03</div>
              <h3>Empezás a medir</h3>
              <p>Desde el primer despacho. El cumplimiento de SLA se calcula a partir de 20 servicios.</p>
            </div>
          </div>
        </div>
      </section>

      {/* ── 9. CTA + Footer ────────────────────────────────── */}
      <section className="pl-cta" id="demo">
        <div className="pl-wrap">
          <h2 className="pl-title">Traé un mes de tus despachos y los medimos</h2>
          <p className="pl-cta__sub">
            Sin cambiar de prestadores ni firmar nada. Te mostramos qué habría pasado con Remo.
          </p>
          <div className="pl-cta__buttons">
            <a href="mailto:caro_barragan@live.com.ar?subject=Demo%20Remo" className="pl-btn pl-btn--amber">Pedir una demo</a>
            <a href="mailto:caro_barragan@live.com.ar?subject=Ventas%20Remo" className="pl-btn pl-btn--border">Hablar con ventas</a>
          </div>
        </div>
      </section>

      <footer className="pl-footer">
        <div className="pl-wrap pl-footer__inner">
          <span className="pl-footer__brand">REMO</span>
          <div className="pl-footer__links">
            <a href="#" className="pl-footer__link">Términos</a>
            <a href="#" className="pl-footer__link">Privacidad</a>
            <a href="mailto:caro_barragan@live.com.ar" className="pl-footer__link">hola@remo.app</a>
          </div>
        </div>
      </footer>
    </div>
  );
}
