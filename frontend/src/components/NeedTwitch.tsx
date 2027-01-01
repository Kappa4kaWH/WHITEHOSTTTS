import { useNavigate } from "../lib/navigation";
import { describeStatus } from "../lib/format";
import { useLive } from "../lib/live";
import { Button } from "./ui";

/** Показує, чого бракує, для налаштувань, які є лише у Twitch. */
export function NeedTwitch() {
  const navigate = useNavigate();
  const { view } = useLive();
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line bg-panel px-4 py-3">
      <p>
        Twitch: {describeStatus(view?.status).text.toLowerCase()}.{" "}
        <span className="text-muted">Ці налаштування запрацюють після підключення.</span>
      </p>
      <Button onClick={() => navigate("integrations")}>До підключення</Button>
    </div>
  );
}
