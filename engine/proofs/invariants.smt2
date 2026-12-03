; Run with z3 engine/proofs/invariants.smt2. Each query negates a law.
; The models and their assumptions are described in ../INVARIANTS.md.
(set-logic ALL)

; check/inference.rs generalize. Suppose the new frontier is the old
; frontier minus environment variables. One hyperedge preserves that relation.
(declare-fun old (Int) Bool)
(declare-fun env (Int) Bool)
(declare-fun edge (Int) Bool)
(define-fun new ((i Int)) Bool (and (old i) (not (env i))))
(define-fun old-hit () Bool (exists ((i Int)) (and (edge i) (old i) (not (env i)))))
(define-fun new-hit () Bool (exists ((i Int)) (and (new i) (edge i))))
(declare-const x Int)
(define-fun old-next () Bool (or (old x) (and old-hit (edge x))))
(define-fun new-next () Bool (or (new x) (and new-hit (edge x) (not (env x)))))
(push)
(assert (or (distinct old-hit new-hit)
            (distinct new-next (and old-next (not (env x))))))
(check-sat)
(pop)

; eval/array.rs offset. Checkpoint extension cannot pass the requested
; scalar index. The residual scan is smaller than a full block.
(declare-const i Int)
(declare-const built Int)
(define-fun blocks () Int (div i 64))
(define-fun residual () Int (mod i 64))
(push)
(assert (and (>= i 0) (>= built 0)))
(assert (or (distinct i (+ (* blocks 64) residual))
            (< residual 0) (>= residual 64) (< blocks 0)
            (and (< built blocks) (> (* (+ built 1) 64) i))))
(check-sat)
(pop)

; The iterator's remaining suffix gives the absolute byte index.
; Input length, byte offset and consumption are bounded by the source.
(declare-const size Int)
(declare-const pos Int)
(declare-const consumed Int)
(declare-const origin Int)
(declare-const limit Int)
(define-fun remaining () Int (- (- size pos) consumed))
(define-fun next () Int (- size remaining))
(push)
(assert (and (<= 0 origin) (<= (+ origin size) limit)
             (<= 0 pos) (<= 0 consumed) (<= consumed (- size pos))))
(assert (or (distinct next (+ pos consumed)) (< next pos)
            (> (+ origin next) limit) (< remaining 0)))
(check-sat)
(pop)

; grammar.rs Mismatch::merge. Model one arbitrary token's membership
; in the expected set. The greatest start wins. Ties merge end and tokens.
(declare-datatypes () ((Failure (mk (start Int) (end Int) (token Bool)))))
(define-fun merge ((a Failure) (b Failure)) Failure
  (ite (> (start a) (start b)) a
    (ite (< (start a) (start b)) b
      (mk (start a) (ite (> (end a) (end b)) (end a) (end b))
          (or (token a) (token b))))))
(declare-const a Failure)
(declare-const b Failure)
(declare-const c Failure)
(push)
(assert (or (distinct (merge a a) a) (distinct (merge a b) (merge b a))
            (distinct (merge (merge a b) c) (merge a (merge b c)))))
(check-sat)
(pop)

; eval.rs div and %. Model floor division by using a positive divisor
; in SMT-LIB. The reconstruction and signed remainder laws hold together.
(declare-const dividend Int)
(declare-const divisor Int)
(define-fun q () Int (ite (> divisor 0) (div dividend divisor)
                          (div (- dividend) (- divisor))))
(define-fun r () Int (ite (> divisor 0) (mod dividend divisor)
                          (- (mod (- dividend) (- divisor)))))
(push)
(assert (distinct divisor 0))
(assert (or (distinct dividend (+ (* q divisor) r))
            (ite (> divisor 0) (or (< r 0) (>= r divisor))
                               (or (> r 0) (<= r divisor)))))
(check-sat)
(pop)

; eval.rs arrange_arguments. Flatten each direct argument, tuple component
; or record field to a distinct source key. Defaults are read separately.
; For any index j, completed results agree with immutable projection and
; future source keys still hold their original values. A single move
; preserves both parts, provided no two non-default slots consume one key.
(declare-const step Int)
(declare-const j Int)
(declare-fun source (Int) Int)
(declare-fun defaulted (Int) Bool)
(declare-fun fallback (Int) Int)
(declare-const original (Array Int Int))
(declare-const temp (Array Int Int))
(declare-const out (Array Int Int))
(declare-const vacant Int)
(define-fun project ((mem (Array Int Int)) (k Int)) Int
  (ite (defaulted k) (fallback k) (select mem (source k))))
(define-fun agrees ((mem (Array Int Int)) (dst (Array Int Int)) (n Int) (k Int)) Bool
  (= (ite (< k n) (select dst k) (project mem k)) (project original k)))
(define-fun moved () (Array Int Int)
  (ite (defaulted step) temp (store temp (source step) vacant)))
(define-fun written () (Array Int Int) (store out step (project temp step)))
(push)
(assert (=> (and (< step j) (not (defaulted j)) (not (defaulted step)))
            (distinct (source step) (source j))))
(assert (agrees temp out step j))
(assert (agrees temp out step step))
(assert (not (agrees moved written (+ step 1) j)))
(check-sat)
(pop)
