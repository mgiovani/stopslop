export const tags = (
  <ul>
    <li className="bg-red-100" />
    <li className="bg-blue-100" />
    <li className="bg-green-100" />
    <li className="bg-amber-100" />
    <li className={cn("rounded", "bg-teal-100")} /> {/* expect: SLOP063 */}
  </ul>
);
