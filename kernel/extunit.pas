(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

unit extunit;

interface

procedure MSMExportArticle;

implementation

uses pcmizver,mizenv,monitor,errhan,mscanner,parser,
     mconsole,inlibr,mobjects,
     _formats, parseraddition, wsmarticle, rsparser, first_identification, trans2analyzer,
     xml_inout,dicthan,
     identify, prepobj, prephan, e_prep,
     inout,inoutmml, builtin, schemhan, lexicon,
     correl,generato,rsanalyzer,enums,
     iocorrel,xmldict,xmlpars,outlibr
     {$IFDEF MDEBUG} ,info,outinfo {$ENDIF};

procedure SaveTheoremsAndSchemes;
 var i: integer; lOutMMLFile: OutMMLFileObj;
begin
  if gTheoremNbr > 0 then
  begin
   lOutMMLFile.OpenFile(MizFileName+'.the');
   lOutMMLFile.Out_XElStart0( elTheorems);
   lOutMMLFile.OutSgn( gImpSgnNames, true);
   for i:=1 to gTheoremNbr do
    with gTheorem[i], lOutMMLFile do
     begin
      Out_XElStart( elTheorem);
      if Definitional then
       begin
        Out_XAttr( atKind, 'D');
        if nDefConstr.Kind <> ikError then
         with nDefConstr do
         begin
          Out_XAttr( atConstrKind, Kind);
          Out_XIntAttr( atConstrNr, Transf( ConstructorKind(Kind), Nr));
         end;
       end
      else Out_XAttr( atKind, 'T');
      Out_XAttrEnd;
      Out_Formula(Theo);
      Out_XElEnd( elTheorem);
     end;
   lOutMMLFile.Out_XElEnd( elTheorems);
   lOutMMLFile.Done;
  end;
  if gSchemeNbr > 0 then
  begin
   lOutMMLFile.OpenFile(MizFileName+'.sch');
   lOutMMLFile.Out_XElStart0( elSchemes);
   lOutMMLFile.OutSgn( gImpSgnNames, true);
   for i:=1 to gSchemeNbr do
    with lOutMMLFile, gScheme[i] do
     if nCanceled then
       Out_XEl1( elCanceled)
     else
      with nSchemeDef^ do
      begin
       Out_XElStart0( elScheme);
       Out_ArgTypes( SchTypes);
       Out_FormulaColl( SchProps);
       Out_XElEnd( elScheme);
      end;
    lOutMMLFile.Out_XElEnd( elSchemes);
    lOutMMLFile.Done;
  end;
end;

procedure MSMExportArticle;
begin
  DrawMizarScreen('Exporter based on MSM Processor');
  GetArticleName; GetEnvironName;
  GetOptions;
  InitExitProc;
  FileExam(MizFileName+ArticleExt);
  DrawArticleName(MizFileName+ArticleExt);

  {$IFDEF MDEBUG} OpenInfoFile; {$ENDIF}
  OpenErrors(MizFileName);

  InitDisplayLine('- Parsing  ');
  FileExam(EnvFileName+'.prf');
  ParseArticle(EnvFileName+'.frx',EnvFileName+'.wsx');

  InitDisplayLine('- MSM      ');
  MSMArticle;
  TransferToExporter;

  InitDisplayLine('- Signature');
  AxiomsAllowed:=true;
  AnalyzeExportArticle;
  if ErrorNbr = 0 then
  begin
   gFormatsColl.Done;
   InitDisplayLine('- Theorems ');
   gPrBlockPtr:=new(ExtPBlockPtr,Init(blMain));
   ExtPBlockPtr(gPrBlockPtr)^.InitPrepData;
   Prepare;
   SaveTheoremsAndSchemes;
  end;
  DrawErrorsMsg(ErrorNbr);
  FinishDrawing;
end;

end.
