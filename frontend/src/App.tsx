import { useState, type ComponentType } from "react";
import { AccessGate } from "./components/AccessGate";
import { LiveProvider } from "./lib/live";
import { NavigationContext } from "./lib/navigation";
import { SpeechProvider } from "./lib/speech";
import { Audio } from "./pages/Audio";
import { Chat } from "./pages/Chat";
import { Control } from "./pages/Control";
import { Dashboard } from "./pages/Dashboard";
import { Events } from "./pages/Events";
import { Integrations } from "./pages/Integrations";
import { Speech } from "./pages/Speech";
import { SettingsPage } from "./pages/SettingsPage";
import { Viewers } from "./pages/Viewers";
import { pages, type PageId } from "./pages/registry";

const content: Record<PageId, ComponentType> = {
  dashboard: Dashboard, chat: Chat, viewers: Viewers, tts: Speech, audio: Audio, events: Events, control: Control,
  integrations: Integrations, settings: SettingsPage,
};

export default function App() {
  return <AccessGate><Main /></AccessGate>;
}

function Main() {
  const [current, setCurrent] = useState<PageId>("dashboard");
  const page = pages.find((p) => p.id === current) ?? pages[0]!;
  const Content = content[page.id];

  return (
    <LiveProvider>
      <SpeechProvider>
      <NavigationContext value={setCurrent}>
        <div className="flex h-full">
          <nav aria-label="Розділи" className="flex w-60 shrink-0 flex-col gap-0.5 overflow-y-auto border-r border-line bg-panel p-3 max-[900px]:w-16">
            <p className="mb-4 flex items-center gap-2.5 px-2.5 py-2 font-semibold">
              <span aria-hidden className="flex h-5 items-center gap-[3px]">
                <i className="h-2 w-1 rounded-full bg-accent" />
                <i className="h-5 w-1 rounded-full bg-accent" />
                <i className="h-3 w-1 rounded-full bg-accent" />
              </span>
              <span className="max-[900px]:sr-only">WHITEHOST TTS</span>
            </p>
            {pages.map(({ id, title, icon: Icon }) => (
              <button
                key={id} type="button" title={title}
                aria-current={id === current ? "page" : undefined}
                onClick={() => setCurrent(id)}
                className="flex items-center gap-3 rounded-md px-2.5 py-2 text-left text-muted hover:bg-raised hover:text-ink aria-[current=page]:bg-raised aria-[current=page]:text-ink"
              >
                <Icon aria-hidden className={`size-[18px] shrink-0 ${id === current ? "text-accent" : ""}`} />
                <span className="max-[900px]:sr-only">{title}</span>
              </button>
            ))}
          </nav>
          <main className="flex min-w-0 flex-1 flex-col overflow-y-auto p-8 max-[900px]:p-5">
            <h1 className="mb-6 text-xl font-semibold">{page.title}</h1>
            <div className="min-h-0 flex-1">
              <Content />
            </div>
          </main>
        </div>
      </NavigationContext>
      </SpeechProvider>
    </LiveProvider>
  );
}
