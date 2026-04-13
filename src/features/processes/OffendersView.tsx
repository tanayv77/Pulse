import { severityToken } from "../../lib/format";
import type { OffenderProcessDto, OffendersDto } from "../../lib/types";

function OffenderRow({ offender }: { offender: OffenderProcessDto }) {
  return (
    <div className="offender-row">
      <span className="offender-row__label">{offender.label}</span>
      <span className="offender-row__process">{offender.processName}</span>
      <div className="offender-row__bar">
        <span
          className={`offender-row__fill tone-${severityToken(offender.severity)}`}
          style={{ width: `${Math.max(6, offender.intensity * 100)}%` }}
        />
      </div>
      <span className="offender-row__value">{offender.valueText}</span>
    </div>
  );
}

export function OffendersView({ offenders }: { offenders: OffendersDto }) {
  return (
    <div className="content content--full">
      <main className="wide-panel">
        <h1 className="screen-title">Offenders</h1>
        <div className="offenders-list">
          <OffenderRow offender={offenders.topCpu} />
          <OffenderRow offender={offenders.topRam} />
          <OffenderRow offender={offenders.biggestCpuRiser} />
          <OffenderRow offender={offenders.newestHeavy} />
        </div>
        <p className="offenders-summary">{offenders.summarySentence}</p>
      </main>
    </div>
  );
}
