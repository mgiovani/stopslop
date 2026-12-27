export function Pier() {
  return (
    <main>
      <header className="backdrop-blur-md">Dover</header> {/* expect: SLOP082 */}
      <a className="transition-all" href="/dover">Dover</a> {/* expect: SLOP083 */}
      <img className="hover:scale-105" src="/pier.jpg" alt="Pier" /> {/* expect: SLOP084 */}
      <i className="absolute bg-teal-300 blur-3xl" /> {/* expect: SLOP085 */}
      <aside className="border-l-4 pl-4">Neap tide</aside> {/* expect: SLOP088 */}
      <i className="bg-gradient-to-r from-teal-500" />
      <i className="bg-gradient-to-r from-teal-500" />
      <i className="bg-gradient-to-r from-teal-500" /> {/* expect: SLOP089 */}
      <motion.p initial={{ opacity: 0 }}>Spring tide</motion.p>
      <motion.p initial={{ opacity: 0 }}>Slack water</motion.p>
      <motion.p initial={{ opacity: 0 }}>High water</motion.p> {/* expect: SLOP090 */}
      <Sparkles /> {/* expect: SLOP091 */}
      <b>🌊 Waves</b> {/* expect: SLOP092 */}
      <i className="size-2 rounded-full animate-ping" /> {/* expect: SLOP093 */}
      <Arrow className="animate-bounce" /> {/* expect: SLOP094 */}
      <div className="animate-marquee">{harbors}</div> {/* expect: SLOP095 */}
      <div className="shadow-[6px_6px_0_#222]">Rising</div> {/* expect: SLOP097 */}
      <svg viewBox="0 0 400 300"> {/* expect: SLOP099 */}
        <rect /><rect /><circle /><circle /><circle /><ellipse /><line /><polygon />
      </svg>
      <div className="rounded-lg border-t-4 p-2">Low water</div> {/* expect: SLOP100 */}
    </main>
  );
}
