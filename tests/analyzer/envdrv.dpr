(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization driver for the environment the analyzer loads: does
// what Analyze (kernel/analyzer.pas) does before reading the article,
// except LoadSGN (the notations, analyzer's own), and writes the state it
// leaves with the iocorrel writer.
//   envdrv article   (after makeenv: .ere, .atr, .ecl, .dfs, .epr in place)
// Writes article.edm: the requirements (gBuiltIn), the constructors after
// their round up, NonZeroTyp, the clusters after their round up, the
// definientia and the property registrations.
// Golden master: PARSDRV=envdrv OUTEXTS=edm tests/parser/run_mml.sh parse
// (with EXTS as in anadrv.sh).

program EnvDrv;

uses mizenv,mconsole,errhan,builtin,correl,identify,iocorrel,enums,xmldict;

var lOut: OutVRFFileObj; r: Requirement; c: ConstructorsKind; i: integer;
begin
 GetArticleName;
 GetEnvironName;
 OpenErrors(MizFileName);
 Load_EnvConstructors;
 Definientia.Init(20);
 LoadDefinitions;
 gPropertiesList.Init(0);
 LoadPropertiesReg;
 lOut.OpenFile(EnvFileName+'.edm');
 lOut.Out_XElStart0(elEnviron);
 lOut.Out_XElStart0(elRequirements);
 for r:=Low(Requirement) to High(Requirement) do lOut.Out_Int(gBuiltIn[r]);
 lOut.Out_XElEnd(elRequirements);
 lOut.Out_XElStart0(elConstructors);
 for c:=Low(ConstructorsKind) to High(ConstructorsKind) do
  for i:=0 to Constr[c].Count-1 do
   lOut.Out_Constructor(ConstrPtr(Constr[c].Items^[i]),i);
 lOut.Out_XElEnd(elConstructors);
 lOut.Out_Type(NonZeroTyp);
 lOut.Out_XElStart0(elRegistrations);
 for i:=0 to RegisteredCluster.Count-1 do
  lOut.Out_RCluster(RClusterPtr(RegisteredCluster.Items^[i]));
 for i:=0 to FunctorCluster.Count-1 do
  lOut.Out_FCluster(FClusterPtr(FunctorCluster.Items^[i]));
 for i:=0 to ConditionalCluster.Count-1 do
  lOut.Out_CCluster(CClusterPtr(ConditionalCluster.Items^[i]));
 lOut.Out_XElEnd(elRegistrations);
 lOut.Out_XElStart0(elDefinientia);
 for i:=0 to Definientia.Count-1 do
  lOut.Out_Definiens(DefiniensPtr(Definientia.Items^[i])^,0);
 lOut.Out_XElEnd(elDefinientia);
 lOut.Out_XElStart0(elPropertyRegistration);
 for i:=0 to gPropertiesList.Count-1 do
  lOut.Out_PropertyReg(PropertyPtr(gPropertiesList.Items^[i]));
 lOut.Out_XElEnd(elPropertyRegistration);
 lOut.Out_XElEnd(elEnviron);
 lOut.Done;
 CloseErrors;
end.
