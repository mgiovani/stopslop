export function Pier() {
  return (
    <main className="p-4"> {/* expect: SLOP102 */}
      <h1 className="mb-4">Tide tables</h1>
      <ul className="mt-4 px-4 py-4">
        <li className="mb-4 pl-4">Dover</li>
        <li className="mb-4 pl-4">Rising</li>
      </ul>
      <p className="mt-2">Neap tide</p>
    </main>
  );
}
