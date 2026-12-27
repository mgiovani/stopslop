export function Harbor() {
  return (
    <main className="h-screen"> {/* expect: SLOP123 */}
      <h1 className="text-7xl">Tide tables for every small harbor on the coast</h1> {/* expect: SLOP106 */}
      <h2>Tides, <em className="font-serif italic">simply</em></h2> {/* expect: SLOP107 */}
      <p className="uppercase">Every small harbor on the coast keeps its own tide table, copied by hand each spring from the port office.</p> {/* expect: SLOP109 */}
      <p className="tracking-[-0.08em]">Neap tide</p> {/* expect: SLOP110 */}
      <p className="leading-tight">Every small harbor on the coast keeps its own tide table, copied by hand each spring from the port office.</p> {/* expect: SLOP111 */}
      <p className="tracking-wide">Every small harbor on the coast keeps its own tide table, copied by hand each spring from the port office.</p> {/* expect: SLOP112 */}
      <p className="text-justify">Spring tide</p> {/* expect: SLOP113 */}
      <p className="max-w-[96ch]">Slack water</p> {/* expect: SLOP114 */}
      <a className="hover:font-bold" href="/dover">Dover</a> {/* expect: SLOP115 */}
      <img src="" alt="Pier" /> {/* expect: SLOP116 */}
      <img src="/pier.jpg" /> {/* expect: SLOP117 */}
      <button><X size={16} /></button> {/* expect: SLOP118 */}
      <div onClick={show}>Show the table</div> {/* expect: SLOP119 */}
      <a className="focus:outline-none" href="/hythe">Hythe</a> {/* expect: SLOP120 */}
      <a href="#">Terms</a> {/* expect: SLOP121 */}
      <div className="z-[9999]">Menu</div> {/* expect: SLOP122 */}
      <div className="w-screen">Map</div> {/* expect: SLOP124 */}
      <img src="https://picsum.photos/400" alt="Pier" /> {/* expect: SLOP126 */}
    </main>
  );
}
