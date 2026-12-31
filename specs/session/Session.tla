------------------------------ MODULE Session ------------------------------
(***************************************************************************)
(* Ciclo de vida de una sesion de transcripcion y del proceso del motor.   *)
(*                                                                         *)
(* Comprueba, en todos los ordenes posibles de eventos, que:               *)
(*   - no se pierde audio aunque el motor se caiga;                        *)
(*   - el audio se descarta solo despues de guardar su texto;              *)
(*   - el modelo no se descarga de la GPU con una sesion activa;           *)
(*   - una sesion que se detiene siempre termina: completa o fallida.      *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS MaxChunks,    \* bloques de audio por sesion
          MaxRestarts   \* reinicios permitidos del motor por sesion

VARIABLES session, engine, captured, transcribed, saved, dropped, restarts

vars == <<session, engine, captured, transcribed, saved, dropped, restarts>>

Active == session \in {"preparing", "recording", "finishing"}

TypeOK ==
  /\ session \in {"idle", "preparing", "recording", "finishing", "done", "failed"}
  /\ engine \in {"stopped", "loading", "ready", "crashed"}
  /\ captured \in 0..MaxChunks
  /\ transcribed \in 0..MaxChunks
  /\ saved \in 0..MaxChunks
  /\ dropped \in 0..MaxChunks
  /\ restarts \in 0..MaxRestarts

Init ==
  /\ session = "idle"
  /\ engine = "stopped"
  /\ captured = 0
  /\ transcribed = 0
  /\ saved = 0
  /\ dropped = 0
  /\ restarts = 0

(* El usuario elige la fuente: el modelo empieza a cargarse en ese momento. *)
SelectSource ==
  /\ session = "idle"
  /\ session' = "preparing"
  /\ engine' = IF engine = "ready" THEN "ready" ELSE "loading"
  /\ UNCHANGED <<captured, transcribed, saved, dropped, restarts>>

Cancel ==
  /\ session = "preparing"
  /\ session' = "idle"
  /\ restarts' = 0
  /\ UNCHANGED <<engine, captured, transcribed, saved, dropped>>

(* Se puede grabar mientras el modelo carga: el audio queda en espera. *)
Start ==
  /\ session = "preparing"
  /\ session' = "recording"
  /\ UNCHANGED <<engine, captured, transcribed, saved, dropped, restarts>>

Capture ==
  /\ session = "recording"
  /\ captured < MaxChunks
  /\ captured' = captured + 1
  /\ UNCHANGED <<session, engine, transcribed, saved, dropped, restarts>>

Stop ==
  /\ session = "recording"
  /\ session' = "finishing"
  /\ UNCHANGED <<engine, captured, transcribed, saved, dropped, restarts>>

Transcribe ==
  /\ session \in {"recording", "finishing"}
  /\ engine = "ready"
  /\ transcribed < captured
  /\ transcribed' = transcribed + 1
  /\ UNCHANGED <<session, engine, captured, saved, dropped, restarts>>

Save ==
  /\ session \in {"recording", "finishing"}
  /\ saved < transcribed
  /\ saved' = saved + 1
  /\ UNCHANGED <<session, engine, captured, transcribed, dropped, restarts>>

DropAudio ==
  /\ dropped < saved
  /\ dropped' = dropped + 1
  /\ UNCHANGED <<session, engine, captured, transcribed, saved, restarts>>

Finish ==
  /\ session = "finishing"
  /\ saved = captured
  /\ session' = "done"
  /\ UNCHANGED <<engine, captured, transcribed, saved, dropped, restarts>>

EngineLoaded ==
  /\ engine = "loading"
  /\ engine' = "ready"
  /\ UNCHANGED <<session, captured, transcribed, saved, dropped, restarts>>

(* Una caida pierde lo transcrito que aun no se guardo: se repite desde ahi. *)
EngineCrash ==
  /\ engine \in {"loading", "ready"}
  /\ engine' = "crashed"
  /\ transcribed' = saved
  /\ UNCHANGED <<session, captured, saved, dropped, restarts>>

EngineRestart ==
  /\ engine = "crashed"
  /\ Active
  /\ restarts < MaxRestarts
  /\ engine' = "loading"
  /\ restarts' = restarts + 1
  /\ UNCHANGED <<session, captured, transcribed, saved, dropped>>

GiveUp ==
  /\ engine = "crashed"
  /\ Active
  /\ restarts = MaxRestarts
  /\ session' = "failed"
  /\ UNCHANGED <<engine, captured, transcribed, saved, dropped, restarts>>

UnloadIdle ==
  /\ engine = "ready"
  /\ ~Active
  /\ engine' = "stopped"
  /\ UNCHANGED <<session, captured, transcribed, saved, dropped, restarts>>

NewSession ==
  /\ session \in {"done", "failed"}
  /\ session' = "idle"
  /\ captured' = 0
  /\ transcribed' = 0
  /\ saved' = 0
  /\ dropped' = 0
  /\ restarts' = 0
  /\ UNCHANGED engine

Next ==
  \/ SelectSource \/ Cancel \/ Start \/ Capture \/ Stop
  \/ Transcribe \/ Save \/ DropAudio \/ Finish
  \/ EngineLoaded \/ EngineCrash \/ EngineRestart \/ GiveUp
  \/ UnloadIdle \/ NewSession

Fairness ==
  /\ WF_vars(Transcribe) /\ WF_vars(Save) /\ WF_vars(Finish)
  /\ WF_vars(EngineLoaded) /\ WF_vars(EngineRestart) /\ WF_vars(GiveUp)

Spec == Init /\ [][Next]_vars /\ Fairness

-----------------------------------------------------------------------------
(* Propiedades de seguridad: nunca debe pasar algo malo. *)

OrderOK == dropped <= saved /\ saved <= transcribed /\ transcribed <= captured

NoLostAudio == session = "done" => saved = captured

NoUnloadWhileActive == Active => engine # "stopped"

(* Propiedad de avance: algo bueno termina pasando. *)
FinishingEnds == (session = "finishing") ~> (session \in {"done", "failed"})
=============================================================================
