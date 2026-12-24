export const tags = (
  <ul>
    <li className="bg-red-100 text-red-800" />
    <li className="bg-blue-100 ring-blue-300" />
    <li className="bg-green-100" />
    <li className="bg-amber-100" />
    <li className="bg-neutral-100 text-slate-700 bg-stone-50" />
    <li className={cn(`bg-${tone}-100`, "bg-brand text-rose")} />
  </ul>
);
