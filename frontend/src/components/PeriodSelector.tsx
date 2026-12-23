interface PeriodSelectorProps {
  fromDate: string;
  toDate: string;
  onChange: (fromDate: string, toDate: string) => void;
}

const MONTH_NAMES = [
  'Enero', 'Febrero', 'Marzo', 'Abril', 'Mayo', 'Junio',
  'Julio', 'Agosto', 'Septiembre', 'Octubre', 'Noviembre', 'Diciembre',
];

function formatPeriod(dateStr: string): string {
  const d = new Date(dateStr + 'T00:00:00');
  return `${MONTH_NAMES[d.getMonth()]} ${d.getFullYear()}`;
}

function toMonthRange(dateStr: string): { year: number; month: number } {
  const d = new Date(dateStr + 'T00:00:00');
  return { year: d.getFullYear(), month: d.getMonth() };
}

function monthToRange(year: number, month: number): { fromDate: string; toDate: string } {
  const fromDate = `${year}-${String(month + 1).padStart(2, '0')}-01`;
  const lastDay = new Date(year, month + 1, 0).getDate();
  const toDate = `${year}-${String(month + 1).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`;
  return { fromDate, toDate };
}

export default function PeriodSelector({ fromDate, onChange }: PeriodSelectorProps) {
  const { year, month } = toMonthRange(fromDate);

  const goPrev = () => {
    const prevMonth = month === 0 ? 11 : month - 1;
    const prevYear = month === 0 ? year - 1 : year;
    const range = monthToRange(prevYear, prevMonth);
    onChange(range.fromDate, range.toDate);
  };

  const goNext = () => {
    const nextMonth = month === 11 ? 0 : month + 1;
    const nextYear = month === 11 ? year + 1 : year;
    const range = monthToRange(nextYear, nextMonth);
    onChange(range.fromDate, range.toDate);
  };

  const goCurrentMonth = () => {
    const now = new Date();
    const range = monthToRange(now.getFullYear(), now.getMonth());
    onChange(range.fromDate, range.toDate);
  };

  return (
    <div className="period-picker">
      <button onClick={goPrev} title="Mes anterior" type="button">
        ←
      </button>
      <span className="period-label">{formatPeriod(fromDate)}</span>
      <button onClick={goNext} title="Mes siguiente" type="button">
        →
      </button>
      <button onClick={goCurrentMonth} title="Ir al mes actual" type="button">
        Hoy
      </button>
    </div>
  );
}
