-- Tighten overly broad seeded keywords (e.g. 'ränta' matching 'dröjsmålsränta' on every invoice footer)
-- and add common farm/fuel keywords (gulf, olssons frö, lantmännen, utsäde, vallfrö, foder).

UPDATE verifier_templates
SET match_keywords = 'låneavisering,amortering,företagslån,landshypotek,almi,skuldränta,låneränta'
WHERE name = 'Lånebetalning (amortering + ränta)'
  AND match_keywords = 'låneavisering,amortering,ränta,företagslån,landshypotek,almi';

UPDATE verifier_templates
SET match_keywords = 'utlägg,privat utlägg'
WHERE name = 'Privat utlägg 25% moms'
  AND match_keywords = 'utlägg,privat';

UPDATE verifier_templates
SET match_keywords = 'telia,telenor,3 sverige,hi3g,tele2,bahnhof,loopia,one.com,dustin,inet,komplett,webhallen,kjell'
WHERE name = 'IT-tjänster 25% moms'
  AND match_keywords = 'telia,telenor,tre,tele2,bahnhof,loopia,one.com,dustin,inet,komplett,webhallen,kjell';

UPDATE verifier_templates
SET match_keywords = 'circle k,okq8,preem,st1,ingo,shell,gulf,diesel,bensin,drivmedel,tankning'
WHERE name = 'Drivmedel 25% moms'
  AND match_keywords = 'circle k,okq8,preem,st1,ingo,shell,diesel,bensin,drivmedel,tankning';

UPDATE verifier_templates
SET match_keywords = 'bauhaus,biltema,jula,hornbach,clas ohlson,beijer,k-rauta,byxmax,byggmax,granngården,olssons frö,lantmännen,utsäde,vallfrö,gödsel,foder'
WHERE name = 'Inköp 25% moms (Material/Verktyg)'
  AND match_keywords = 'bauhaus,biltema,jula,hornbach,clas ohlson,beijer,k-rauta,byxmax,byggmax,granngården';
