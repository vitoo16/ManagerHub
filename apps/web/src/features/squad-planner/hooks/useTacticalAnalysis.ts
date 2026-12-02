import { useEffect, useMemo, useState } from 'react';
import { analyzeRoleInteractions, diagnoseTacticalScenario, previewTacticalAlternatives, type SquadSolution, type TacticalScenario } from '@managerhub/domain';
import type { NativeSourceSelection } from '../../native-desktop/native-contract';
import type { TacticalAnalysis } from '../../native-desktop/native-tactical-contract';
import { nativeSelection, nativeSelectionError } from '../../native-desktop/native-transport';

type Query = {id:string;scenario:TacticalScenario;solution:SquadSolution;data?:TacticalAnalysis;error?:string};

export function useTacticalAnalysis(source: NativeSourceSelection | undefined, scenario: TacticalScenario, solution: SquadSolution | null) {
  const [result,setResult] = useState<Query | null>(null);
  const [retry,setRetry] = useState(0);
  const browser = useMemo<TacticalAnalysis | null>(() => source ? null : {
    shape:diagnoseTacticalScenario(scenario,solution),roles:analyzeRoleInteractions(scenario,solution),
    advisor:previewTacticalAlternatives(scenario,solution)
  },[source,scenario,solution]);
  useEffect(()=>{
    if (!source || !solution) return;
    let disposed=false;
    let timer:ReturnType<typeof setTimeout>;
    const compute = async (attempt:number) => {
      try {
        const data=await nativeSelection.tactical(source,scenario,solution);
        if(!disposed)setResult({id:source.id,scenario,solution,data});
      } catch(err) {
        if(disposed)return;
        if(err==='busy' && attempt<8)timer=setTimeout(()=>void compute(attempt+1),150);
        else setResult({id:source.id,scenario,solution,error:nativeSelectionError(err)});
      }
    };
    timer=setTimeout(()=>void compute(0),100);
    return ()=>{disposed=true;clearTimeout(timer);};
  },[source,scenario,solution,retry]);
  const current = source && result?.id===source.id && result.scenario===scenario && result.solution===solution ? result : null;
  return {data:browser ?? current?.data, pending:!!source && !current, error:current?.error,
    retry:()=>{setResult(null);setRetry(value=>value+1);}};
}
