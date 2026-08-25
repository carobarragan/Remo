import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useTowOperator } from "../contexts/TowOperatorContext";
import CountdownTimer from "../components/CountdownTimer";
import { useToast } from "../components/Toast";

export default function TowOffer() {
  const { t } = useLang();
  const nav = useNavigate();
  const { toast } = useToast();
  const { offers, acceptOffer, rejectOffer, setDispatch } = useTowOperator();
  const offer = offers[0] ?? null;

  useEffect(() => {
    if (!offer) nav("/operator", { replace: true });
  }, [offer, nav]);

  if (!offer) return null;

  async function handleAccept() {
    try {
      const result = await acceptOffer(offer!.offer_id);
      setDispatch({ id: result.dispatch_id } as any);
      nav(`/operator/service/${result.dispatch_id}`);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  async function handlePass() {
    try {
      await rejectOffer(offer!.offer_id);
      nav("/operator", { replace: true });
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  function handleExpire() {
    nav("/operator", { replace: true });
  }

  return (
    <div className="to-offer-fullscreen">
      <div className="to-offer-fs-header">
        <span className="to-offer-fs-label">{t("to.offerNew")}</span>
        <CountdownTimer
          expiresAt={offer.expires_at}
          onExpire={handleExpire}
          className="to-offer-fs-timer"
        />
      </div>

      <div className="to-offer-fs-body">
        <h1 className="to-offer-fs-vehicle">{offer.vehicle_plate}</h1>

        {offer.incident_lat != null && offer.incident_lon != null && (
          <div className="to-offer-fs-locations">
            <div className="to-offer-fs-loc">
              <span className="to-offer-fs-dot to-offer-fs-dot--filled" />
              <div>
                <strong>{offer.incident_lat.toFixed(4)}, {offer.incident_lon.toFixed(4)}</strong>
              </div>
            </div>
          </div>
        )}
      </div>

      <div className="to-offer-fs-footer">
        <button className="to-offer-fs-accept" onClick={handleAccept}>
          {t("to.accept")}
        </button>
        <button className="to-offer-fs-pass" onClick={handlePass}>
          {t("to.pass")}
        </button>
      </div>
    </div>
  );
}
