export function Harbor() {
  return (
    <main>
      <span className="rounded-full px-3 text-sm">Now in beta</span> {/* expect: SLOP077 */}
      <h1>Tide tables</h1>
      <h3>Spring tide</h3> {/* expect: SLOP075 */}
      <Card>
        <div className="rounded-lg border p-4">Neap tide</div> {/* expect: SLOP073 */}
      </Card>
      <section>
        <Card>High water</Card>
        <Card>Low water</Card>
        <Card>Slack water</Card> {/* expect: SLOP074 */}
      </section>
      <div>
        <div className="size-10 rounded-xl bg-muted"><Moon /></div> {/* expect: SLOP076 */}
        <h4>Moon phase</h4>
      </div>
      <b>01</b> {/* expect: SLOP078 */}
      <b>02</b>
      <div className="rounded-md p-5 shadow-md">
        <p>Rising</p>
        <p>Rising</p> {/* expect: SLOP079 */}
        <p>Rising</p>
      </div>
      <div className="relative overflow-hidden">
        <ul className="absolute top-full">{harbors}</ul> {/* expect: SLOP080 */}
      </div>
      <p className="rounded bg-muted">Dover</p> {/* expect: SLOP081 */}
    </main>
  );
}
