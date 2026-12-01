import {Button} from '@managerhub/ui';
import {useTranslation} from 'react-i18next';
export default function NativeScoutStatus({loading,error,retry}:{loading:boolean;error:string|null;retry:()=>void}){
  const {t}=useTranslation();
  if(error)return <p role="alert">{t(error)} <Button variant="quiet" onClick={retry}>{t('Retry')}</Button></p>;
  return loading?<p role="status">{t('Calculating native scouting report…')}</p>:null;
}
