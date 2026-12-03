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

; check/inference.rs data_cap. A node is a nominal declaration after erasing
; its parameters. The frontier contains bodies whose outgoing edges remain
; to be traversed, including unfinished recursive calls. Discovered nodes
; are exactly the union of the frontier and completed nodes.
(declare-fun completed (Int) Bool)
(declare-fun frontier (Int) Bool)
(declare-fun member-edge (Int Int) Bool)
(declare-fun reachable (Int) Bool)
(declare-const current Int)
(declare-const u Int)
(declare-const v Int)
(define-fun discovered ((n Int)) Bool (or (completed n) (frontier n)))
(define-fun completed-next ((n Int)) Bool (or (completed n) (= n current)))
(define-fun frontier-next ((n Int)) Bool
  (and (not (completed-next n)) (or (frontier n) (member-edge current n))))
(define-fun discovered-next ((n Int)) Bool (or (completed-next n) (frontier-next n)))
(push)
(assert (frontier current))
(assert (reachable current))
(assert (=> (discovered v) (reachable v)))
(assert (=> (member-edge current v) (reachable v)))
(assert (=> (and (completed u) (member-edge u v)) (discovered v)))
; Completing one node cannot forget a discovery, invent an unreachable
; node, or leave an undiscovered edge from any completed node.
(assert (or (and (discovered v) (not (discovered-next v)))
            (and (discovered-next v) (not (reachable v)))
            (and (completed-next u) (member-edge u v) (not (discovered-next v)))))
(check-sat)
(pop)

; eval/lifetime.rs. A snapshot freezes the local name-to-cell map. The parent
; is a frame identity, so both lookups read its current binding for the query.
; This also covers module frames with cells initialized after capture.
(declare-const local-names (Array Int Int))
(declare-const parent-before Int)
(declare-const parent-after Int)
(declare-fun inherited (Int Int) Int)
(declare-const queried-name Int)
(declare-const installed-name Int)
(declare-const installed-cell Int)
(declare-const installed Bool)
(declare-const cells (Array Int Int))
(declare-const written-cell Int)
(declare-const written-value Int)
(define-fun lookup ((names (Array Int Int)) (parent Int)) Int
  (ite (= (select names queried-name) (- 1)) (inherited parent queried-name)
       (select names queried-name)))
(define-fun names-after () (Array Int Int)
  (ite installed (store local-names installed-name installed-cell) local-names))
(define-fun reused () Bool (and (not installed) (= parent-before parent-after)))
(define-fun captured-cell () Int (lookup local-names parent-before))
(define-fun fresh-cell () Int (lookup names-after parent-after))
(define-fun chosen-cell () Int (ite reused captured-cell fresh-cell))
(define-fun cells-after () (Array Int Int) (store cells written-cell written-value))
(push)
(assert (or (distinct chosen-cell fresh-cell)
            (distinct (select cells-after captured-cell)
                      (ite (= captured-cell written-cell) written-value
                           (select cells captured-cell)))))
(check-sat)
(pop)

; A split drops at most the prefix of the field preceding a delimiter.
; The matching primitives return scalar boundaries. The arithmetic below
; checks region containment and strict progress for every nonempty region.
(declare-const region-size Int)
(declare-const dropped Int)
(declare-const token-size Int)
(declare-const trim-size Int)
(declare-const delim-size Int)
(define-fun token-end () Int (- (+ dropped token-size) trim-size))
(define-fun resume-at () Int (+ dropped token-size delim-size))
(push)
(assert (and (<= 0 dropped) (<= 0 trim-size token-size)
             (<= 0 delim-size 4) (<= resume-at region-size)
             (=> (= delim-size 0) (and (= resume-at region-size) (= trim-size 0)))))
(assert (not (and (<= 0 dropped token-end resume-at region-size)
                  (=> (> region-size 0) (> resume-at 0)))))
(check-sat)
(pop)

; A frozen outer index followed by a frozen field. The method has finished,
; so commit its result into the latest outer value, retaining unrelated slots.
(declare-const root-now (Array Int (Array Int Int)))
(declare-const slot-key Int)
(declare-const field-key Int)
(declare-const probe-slot Int)
(declare-const probe-field Int)
(declare-const method-result Int)
(define-fun root-after () (Array Int (Array Int Int))
  (store root-now slot-key (store (select root-now slot-key) field-key method-result)))
(push)
(assert (distinct (select (select root-after probe-slot) probe-field)
                  (ite (and (= slot-key probe-slot) (= field-key probe-field))
                       method-result (select (select root-now probe-slot) probe-field))))
(check-sat)
(pop)
