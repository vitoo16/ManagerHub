import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import { FORMATIONS, type FormationId, type SquadSolution } from '@managerhub/domain';
import { Icon, Status } from '@managerhub/ui';

type Props = {
  formation: FormationId;
  sourceName: string;
  playerCount: number;
  native?: boolean;
  busy?: boolean;
  solution: SquadSolution | null;
  onChangeFormation: (formation: FormationId) => void;
};

const FORMATION_OPTIONS = Object.keys(FORMATIONS) as FormationId[];

function SquadControlBar({ formation, sourceName, playerCount, native = false, busy = false, solution, onChangeFormation }: Props) {
  const { t } = useTranslation();
  return <div className="squad-control-row">
    <label className="squad-formation-control">{t("Formation")}
      <select aria-label={t("Formation")} disabled={busy} value={formation} onChange={event => onChangeFormation(event.target.value as FormationId)}>
        {FORMATION_OPTIONS.map(option => <option key={option} value={option}>{option}</option>)}
      </select>
    </label>
    <div className="squad-source-label"><Icon name="shield" size={15}/>
      <span>{sourceName} · {playerCount.toLocaleString()} {t('players')} · {t(native ? 'Native save session' : 'Imported data only')}</span>
    </div>
    <Status tone={solution?.complete ? 'positive' : 'warning'}>{t(busy ? 'Loading…' : solution?.complete ? 'Starting eleven ready' : 'Starting eleven incomplete')}</Status>
  </div>;
}

export default memo(SquadControlBar);
