import { useNavigate } from "../lib/navigation";
import { describeStatus } from "../lib/format";
import { useLive } from "../lib/live";
import { Button } from "./ui";

/** Показує, чого бракує, коли Twitch не підключено. */
export function NeedTwitch() {
  const navigate = useNavigate();
  const { view } = useLive();
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line bg-panel px-4 py-3">
      <p>
        Twitch: {describeStatus(view?.status).text.toLowerCase()}.{" "}
        <span className="text-muted">Чат, події та модерація запрацюють після підключення.</span>
      </p>
      <Button onClick={() => navigate("integrations")}>До підключення</Button>
    </div>
  );
}
