import { useState } from 'react';

export function useVisitedTabs<Section extends string>(initial: Section) {
  const [section, setSection] = useState<Section>(initial);
  const [visited, setVisited] = useState<ReadonlySet<Section>>(() => new Set([initial]));
  const changeSection = (next: Section) => {
    setSection(next);
    setVisited(previous => previous.has(next) ? previous : new Set([...previous, next]));
  };
  return { section, visited, changeSection };
}
