export function Tide({ label }: Props) {
  return (
    <main className="border-[#112233]">
      <p className="bg-white text-gray-400">{label}</p> {/* expect: SLOP103 */}
      <p className="bg-blue-800 text-gray-200">{label}</p> {/* expect: SLOP104 */}
      <p className="bg-[#0b1a30]">{label}</p>
      <p className="text-[#f2eee7]">{label}</p> {/* expect: SLOP105 */}
    </main>
  );
}
