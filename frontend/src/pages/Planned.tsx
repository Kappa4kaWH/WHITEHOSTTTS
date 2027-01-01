import type { Page } from "./registry";

export function Planned({ page }: { page: Page & { planned: NonNullable<Page["planned"]> } }) {
  const Icon = page.icon;
  return (
    <div className="max-w-xl rounded-lg border border-dashed border-line p-6">
      <Icon className="size-6 text-muted" aria-hidden />
      <p className="mt-4 text-base font-semibold">Ще не реалізовано</p>
      <p className="mt-1 text-muted">{page.planned.about}</p>
      <p className="mt-4 text-accent">{page.planned.stage} плану розробки</p>
    </div>
  );
}
