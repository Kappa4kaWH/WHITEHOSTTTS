import { describeStatus } from "../lib/format";
import { useLive } from "../lib/live";
import { useNavigate } from "../lib/navigation";
import { Button } from "./ui";

/** Показує, чого бракує, коли жодну платформу не підключено. */
export function NeedPlatform() {
  const navigate = useNavigate();
  const { view, youtube } = useLive();
  if (!view || !youtube || view.status.state === "connected" || youtube.status.state === "connected") return null;
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line bg-panel px-4 py-3">
      <p>
        Twitch: {describeStatus(view.status).text.toLowerCase()}. YouTube: {describeStatus(youtube.status).text.toLowerCase()}.{" "}
        <span className="text-muted">Чат, події та модерація запрацюють після підключення.</span>
      </p>
      <Button onClick={() => navigate("integrations")}>До підключення</Button>
    </div>
  );
}
