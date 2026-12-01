import {Button} from '@managerhub/ui';
import {useTranslation} from 'react-i18next';
export default function NativeScoutStatus({loading,error,retry,message='Calculating native scouting report…'}:{loading:boolean;error:string|null;retry:()=>void;message?:string}){
  const {t}=useTranslation();
  if(error)return <p role="alert">{t(error)} <Button variant="quiet" onClick={retry}>{t('Retry')}</Button></p>;
  return loading?<p role="status">{t(message)}</p>:null;
}
