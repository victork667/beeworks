# Infraestrutura — Superfície e Mecânica

Esta página descreve o **esqueleto** sobre o qual toda ferramenta se apoia:
a fábrica de plugins, os serviços injetados, o snap, a duplicação e os atalhos.

## A fábrica: como uma ferramenta nasce

Cada DLL de ferramenta exporta **exatamente** as mesmas duas funções:

```
CreateAppComponent()        → cria o componente para o host
CreateDrawCoreComponent()   → cria o componente específico do host
```

### O que acontece quando o host carrega uma ferramenta

```
1. Host lê component_list.json
2. Encontra: { "file": "RectangleTool", "hosts": ["draw", "designer"] }
3. Dll: LoadLibrary("RectangleTool.dll")
4. HOST chama CreateAppComponent() OU CreateDrawCoreComponent()
   ├─ CreateDrawCoreComponent quando o host é um editor vetorial
   └─ CreateAppComponent quando o host é genérico (não editor)

5. A função devolve um ponteiro para o componente base
6. Host chama o contrato do componente:
   ├─ GetApp()                       → acesso à aplicação
   ├─ GetActiveDoc()                 → documento atual
   ├─ GetActiveView()                → vista atual
   ├─ GetComponentManager()          → descobre outros plugins
   ├─ GetAppPrefs()                  → preferências do usuário
   ├─ GetStateMachine()              → máquina de estados
   ├─ GetTransactionMgr()            → undo/redo
   ├─ GetTreeManager()               → árvore de objetos
   ├─ GetZoomManager()               → zoom da vista
   ├─ GetStatusManager()             → barra de status
   ├─ GetMousePt()                   → posição do mouse
   ├─ GetModifierKeyManager()        → estado dos modificadores
   └─ IsPenTabletInUse()            → mesa digitalizadora ativa?
```

**Lição:** a ferramenta nunca procura esses serviços por conta própria.
Ela recebe. Se você quer uma ferramenta que rode em dois produtos, não precisa
de código condicional — o host injeta o contexto certo.

### O contrato de fábrica é extensível

```
PluginBaseToolCore(27 símbolos) + BaseToolCore(1112 símbolos)
    ├─ BaseToolCore contém toda a infraestrutura comum
    │   ├─ getters de serviços (GetApp, GetActiveDoc, etc)
    │   ├─ setup de atalhos (SetupShortcutKeyTable, SetupDefaultShortcutKeyTable)
    │   ├─ mostrar menu de contexto (ShowContextMenu)
    │   └─ duplicação (HandlePluginDuplicate)
    │
    └─ PluginBaseToolCore contém o contrato de plugin
        ├─ componentes serializáveis (SerializableProperty<T>)
        ├─ estado de profundidade (DeepFreezeHierarchy / Thaw)
        └─ preferências (LinkedFileProperties)
```

---

## Snap (restrição) como objeto injetado

O snap não é uma flag booleana. É uma **interface** que qualquer ferramenta consulta:

```
IConstraint (interface)
    ├─ AutoAnchor       → snap a ponto automático
    ├─ EdgeAnchor       → snap a borda
    ├─ NodeAnchorBase   → snap a nó
    ├─ ObjectAnchor     → snap a objeto
    ├─ UserAnchor       → snap a guia do usuário
    └─ BBoxAnchor       → snap a caixa delimitadora

AnchorManager
    ├─ gerencia o conjunto ativo de constraints
    ├─ SetActiveConstraint(IConstraint*) → injeta a atual
    └─ FindClosestAnchor(ponto) → devolve o ponto snap mais próximo
```

### Como cada ferramenta usa snap

```
Durante arrasto:
    ├─ PickTool: snap a nó/guia ao mover objeto
    ├─ NodeEdit: snap a nó ao mover nó
    └─ Ferramenta de forma: snap a guia ao definir o retângulo

Nenhuma ferramenta implementa o algoritmo de snap.
Ela só consulta FindClosestAnchor e ajusta a posição.
```

---

## Congelamento de hierarquia

Quando o usuário arrasta um objeto, a ferramenta não pode recalcular a árvore
de objetos a cada mouseMove — isso travava.

```
DeepFreezeHierarchy()
    ├─ congela notificações de mudança na árvore
    ├─ objetos podem ser movidos sem disparar recálculo de layout
    └─ display: mostra moldura (não conteúdo completo)

Thaw()
    ├─ descongela a árvore
    ├─ recálculo disparado para a nova posição
    └─ display: conteúdo completo re-renderizado
```

---

## Duplicação

Quando o usuário copia e cola um objeto que tem efeitos:

```
HandlePluginDuplicate(contexto_de_duplicacao)
    ├─ recebe WNodeHandle do original e do clone
    ├─ clona as propriedades do efeito
    └─ anexa ao clone

MergeDuplicationContext / TemporaryDuplicationContext
    ├─ merge: se objeto já existe, mescla propriedades
    └─ temporário: cria novo contexto descartável
```

---

## DataSource genérico

O contrato de DataSource é genérico e aparece em toda ferramenta:

```
DataSource<T> (template)
    ├─ ReadFirst()     → primeiro objeto da seleção
    ├─ ReadNext()      → próximo objeto (seleção múltipla)
    ├─ SetData(key)    → escreve valor no campo key
    ├─ SetDataDirty()  → marca alteração pendente
    ├─ MarkAllDataAsChanged() → revisão completa
    ├─ MergeChangedData() → consolida alterações
    ├─ ValidateData()  → checa limites
    ├─ ApplyChanges()  → aplica ao modelo
    └─ GetChangedDataFlags() → o que mudou

PartialDataSource<T>
    ├─ Lê só os campos comuns de uma seleção
    ├─ Se um campo difere entre objetos, retorna "—" (blank)
    └─ Usado para editar múltiplos objetos ao mesmo tempo
```

---

## Atalhos

Cada ferramenta tem sua própria tabela de atalho:

```
SetupShortcutKeyTable(guid_da_ferramenta)
    ├─ registra teclas específicas da ferramenta
    └─ exemplo: "V" para Pick, "F6" para Ellipse

SetupDefaultShortcutKeyTable()
    ├─ tabela padrão (quando a ferramenta não tem atalhos próprios)
    └─ IsModifierActive(modificador) → Shift/Ctrl/Alt/qual combinação?
```

---

## Propriedades serializáveis

As propriedades da ferramenta (tipo de elipse, raio de canto do retângulo, etc)
não são armazenadas soltas. São objetos serializáveis:

```
SerializableProperty<T>
    ├─ guarda valor de uma propriedade
    ├─ serializa para arquivo/salvar
    └─ GetPropertyId() → ID único da propriedade

LinkedFileProperties
    ├─ propriedades que se referem a arquivos externos
    ├─ GetPropertiesFromNode() → lê propriedades do nó
    ├─ ApplyPropertiesToNode() → escreve no nó
    └─ GetPropertyId() → identifica a propriedade
```

---

## Tabela: mecanismos transversais

| Mecanismo | O que resolve | Implementação |
|---|---|---|
| Fábrica de plugin | extensibilidade | 2 exports por DLL |
| Injeção de contexto | reuso entre hosts | contrato de interface |
| IConstraint | snap genérico | interface injetada |
| DeepFreezeHierarchy | performance em arrasto | congelar/descongelar |
| PartialDataSource | seleção múltipla | merge de valores |
| HandlePluginDuplicate | cópia com efeitos | clonagem de propriedade |
| Atalhos por ferramenta | teclas contextuais | SetupShortcutKeyTable |
| SaveExitAndReturnState | troca de ferramenta sem perder | snapshot de estado |
| SerializableProperty | persistência | ID + valor tipado |