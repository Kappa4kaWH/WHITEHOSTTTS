import { useOverlay } from "../lib/useOverlay";
import { ErrorNote, Slider, Toggle } from "./ui";

/** Керування віконцем чату з головного вікна. */
export function OverlayControls() {
  const { settings, error, update } = useOverlay();
  if (!settings) return error ? <ErrorNote>{error}</ErrorNote> : <p className="text-muted">Завантаження…</p>;
  const { open, locked, clickThrough, opacity, fontSize } = settings;
  return (
    <div className="divide-y divide-line">
      {error && <ErrorNote>{error}</ErrorNote>}
      <Toggle
        label="Показувати віконце" hint="Чат усіх платформ поверх інших вікон"
        checked={open} onChange={(value) => update({ open: value })}
      />
      <Toggle
        label="Зафіксувати положення" hint="Віконце не можна пересунути або змінити його розмір"
        checked={locked} onChange={(value) => update({ locked: value })}
      />
      <Toggle
        label="Пропускати кліки" hint="Зафіксоване віконце не заважає натискати на те, що під ним"
        checked={clickThrough} onChange={(value) => update({ clickThrough: value })}
      />
      <Slider
        label="Фон" text={opacity === 0 ? "Прозорий" : `${opacity} %`} min={0} max={100} step={5} value={opacity}
        onChange={(e) => update({ opacity: Number(e.target.value) })}
      />
      <Slider
        label="Розмір тексту" text={`${fontSize} px`} min={12} max={36} step={1} value={fontSize}
        onChange={(e) => update({ fontSize: Number(e.target.value) })}
      />
      <p className="px-4 pt-3 text-muted">
        Гру запускайте в режимі «вікно без рамки»: поверх повноекранного режиму Windows не показує інші вікна.
      </p>
    </div>
  );
}
